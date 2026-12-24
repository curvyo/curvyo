//! The metrics endpoint (yccg-cloud criterion 98, adrs.md §e.3): seven families in the Prometheus
//! text format, behind a bearer token, on a listener of its own.
//!
//! Every label value is a word of a fixed list here; no family names a room, an account, a
//! device, an address or a document. The counters are atomics shared with the hub and the
//! accounts task; the gauges are asked of the hub at each scrape.

use std::fmt::Write as _;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use axum::Router;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use curvyo_account_core::audit::{Event, Failure};
use curvyo_sync_core::{NackReason, RefusalReason, RelayFrame};
use tokio::net::TcpListener;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;

use crate::config_metrics::MetricsToken;
use crate::hub::ToHub;

/// The words of `curvyo_refusals_total{reason}`, by [`refusal_word`].
pub(crate) const REFUSAL_WORDS: [&str; 14] = [
    "used",
    "expired",
    "not-a-member",
    "too-large",
    "protocol",
    "removed",
    "unknown",
    "locked",
    "busy",
    "forbidden",
    "rate",
    "deleted",
    "login-required",
    "account-disabled",
];
/// The words of `curvyo_nacks_total{reason}`.
pub(crate) const NACK_WORDS: [&str; 4] = ["rate", "store", "full", "tagged"];
/// The words of `curvyo_logins_total{result}`.
pub(crate) const LOGIN_WORDS: [&str; 3] = ["ok", "refused", "provider-error"];
/// The words of `curvyo_connections{kind}`.
pub(crate) const CONNECTION_WORDS: [&str; 4] = ["room", "pairing", "backup", "channel"];

fn refusal_index(reason: RefusalReason) -> usize {
    match reason {
        RefusalReason::Used => 0,
        RefusalReason::Expired => 1,
        RefusalReason::NotAMember => 2,
        RefusalReason::TooLarge => 3,
        RefusalReason::Protocol => 4,
        RefusalReason::Removed => 5,
        RefusalReason::Unknown => 6,
        RefusalReason::Locked => 7,
        RefusalReason::Busy => 8,
        RefusalReason::Forbidden => 9,
        RefusalReason::Rate => 10,
        RefusalReason::Deleted => 11,
        RefusalReason::LoginRequired => 12,
        RefusalReason::AccountDisabled => 13,
    }
}

fn nack_index(reason: NackReason) -> usize {
    match reason {
        NackReason::Rate => 0,
        NackReason::Store => 1,
        NackReason::Full => 2,
        NackReason::Tagged => 3,
    }
}

/// The counters of the run, from the start of the process.
#[derive(Debug, Default)]
pub(crate) struct Counters {
    refusals: [AtomicU64; 14],
    nacks: [AtomicU64; 4],
    logins: [AtomicU64; 3],
}

impl Counters {
    /// Counts a frame the relay sends: a `Refused` or a `Nack`.
    pub(crate) fn sent(&self, frame: &RelayFrame) {
        match frame {
            RelayFrame::Refused { reason } => {
                self.refusals[refusal_index(*reason)].fetch_add(1, Ordering::Relaxed);
            }
            RelayFrame::Nack { reason, .. } => {
                self.nacks[nack_index(*reason)].fetch_add(1, Ordering::Relaxed);
            }
            _ => {}
        }
    }

    /// Counts a sign-in by its audit event: a web or app sign-in is `ok`, a provider's error or a
    /// refused code exchange `provider-error`, every other failure and a refusal by the filters
    /// `refused` **(Proposal)**.
    pub(crate) fn audited(&self, event: &Event) {
        let result = match event {
            Event::Signin { .. } | Event::SigninApp { .. } => 0,
            Event::SigninRefused { .. } => 1,
            Event::SigninFailed { reason, .. } => match reason {
                Failure::ProviderError | Failure::Token => 2,
                _ => 1,
            },
            _ => return,
        };
        self.logins[result].fetch_add(1, Ordering::Relaxed);
    }
}

/// What the hub reports at a scrape.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Gauges {
    /// Connections by [`CONNECTION_WORDS`].
    pub(crate) connections: [u64; 4],
    /// Rooms the relay holds.
    pub(crate) rooms: u64,
    /// Bytes every room stores.
    pub(crate) stored_bytes: u64,
}

/// The `# HELP` and `# TYPE` lines of a family.
fn family(out: &mut String, name: &str, kind: &str, help: &str) {
    let _ = writeln!(out, "# HELP {name} {help}\n# TYPE {name} {kind}");
}

/// One labelled sample per word.
fn labelled(out: &mut String, name: &str, label: &str, words: &[&str], values: &[u64]) {
    for (word, value) in words.iter().zip(values) {
        let _ = writeln!(out, "{name}{{{label}=\"{word}\"}} {value}");
    }
}

fn loaded<const N: usize>(counters: &[AtomicU64; N]) -> [u64; N] {
    std::array::from_fn(|i| counters[i].load(Ordering::Relaxed))
}

/// The text of one scrape.
pub(crate) fn render(gauges: &Gauges, counters: &Counters) -> String {
    let mut out = String::new();
    family(
        &mut out,
        "curvyo_connections",
        "gauge",
        "Open connections by kind; a channel counted once.",
    );
    labelled(
        &mut out,
        "curvyo_connections",
        "kind",
        &CONNECTION_WORDS,
        &gauges.connections,
    );
    family(&mut out, "curvyo_rooms", "gauge", "Rooms the server holds.");
    let _ = writeln!(out, "curvyo_rooms {}", gauges.rooms);
    family(
        &mut out,
        "curvyo_stored_bytes",
        "gauge",
        "Bytes every room stores.",
    );
    let _ = writeln!(out, "curvyo_stored_bytes {}", gauges.stored_bytes);
    family(
        &mut out,
        "curvyo_refusals_total",
        "counter",
        "Refused frames sent, by reason.",
    );
    labelled(
        &mut out,
        "curvyo_refusals_total",
        "reason",
        &REFUSAL_WORDS,
        &loaded(&counters.refusals),
    );
    family(
        &mut out,
        "curvyo_nacks_total",
        "counter",
        "Nack frames sent, by reason.",
    );
    labelled(
        &mut out,
        "curvyo_nacks_total",
        "reason",
        &NACK_WORDS,
        &loaded(&counters.nacks),
    );
    family(
        &mut out,
        "curvyo_logins_total",
        "counter",
        "Sign-ins, by result.",
    );
    labelled(
        &mut out,
        "curvyo_logins_total",
        "result",
        &LOGIN_WORDS,
        &loaded(&counters.logins),
    );
    family(
        &mut out,
        "curvyo_build_info",
        "gauge",
        "The server's version.",
    );
    let _ = writeln!(
        out,
        "curvyo_build_info{{version=\"{}\"}} 1",
        env!("CARGO_PKG_VERSION")
    );
    out
}

/// Whether `given` equals `token`, in time that depends on the lengths only.
fn same(given: &[u8], token: &[u8]) -> bool {
    if given.len() != token.len() {
        return false;
    }
    given
        .iter()
        .zip(token)
        .fold(0u8, |diff, (a, b)| diff | (a ^ b))
        == 0
}

#[derive(Clone)]
struct Endpoint {
    token: Arc<MetricsToken>,
    counters: Arc<Counters>,
    hub: mpsc::UnboundedSender<ToHub>,
}

async fn scrape(State(endpoint): State<Endpoint>, headers: HeaderMap) -> Response {
    let given = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.as_bytes().strip_prefix(b"Bearer "))
        .unwrap_or_default();
    if !same(given, endpoint.token.expose().as_bytes()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let (reply, answer) = oneshot::channel();
    if endpoint.hub.send(ToHub::Metrics { reply }).is_err() {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    let Ok(gauges) = answer.await else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    (
        [(header::CONTENT_TYPE, "text/plain; version=0.0.4")],
        render(&gauges, &endpoint.counters),
    )
        .into_response()
}

/// Serves `GET /metrics` on `listener` until `stop` turns true.
pub(crate) fn serve(
    listener: TcpListener,
    token: MetricsToken,
    counters: Arc<Counters>,
    hub: mpsc::UnboundedSender<ToHub>,
    mut stop: watch::Receiver<bool>,
) -> JoinHandle<()> {
    let app = Router::new()
        .route("/metrics", get(scrape))
        .with_state(Endpoint {
            token: Arc::new(token),
            counters,
            hub,
        });
    tokio::spawn(async move {
        let _ = axum::serve(listener, app)
            .with_graceful_shutdown(async move {
                let _ = stop.wait_for(|stop| *stop).await;
            })
            .await;
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_label_is_a_fixed_word_and_the_seven_families_are_there() {
        let counters = Counters::default();
        counters.sent(&RelayFrame::Refused {
            reason: RefusalReason::Rate,
        });
        counters.sent(&RelayFrame::Nack {
            client_id: 7,
            reason: NackReason::Full,
        });
        let text = render(
            &Gauges {
                connections: [3, 1, 0, 2],
                rooms: 2,
                stored_bytes: 4096,
            },
            &counters,
        );
        assert!(
            text.contains("curvyo_connections{kind=\"room\"} 3\n"),
            "{text}"
        );
        assert!(text.contains("curvyo_connections{kind=\"channel\"} 2\n"));
        assert!(text.contains("curvyo_rooms 2\n"));
        assert!(text.contains("curvyo_stored_bytes 4096\n"));
        assert!(text.contains("curvyo_refusals_total{reason=\"rate\"} 1\n"));
        assert!(text.contains("curvyo_nacks_total{reason=\"full\"} 1\n"));
        assert!(text.contains("curvyo_logins_total{result=\"ok\"} 0\n"));
        let mut families: Vec<&str> = text
            .lines()
            .filter_map(|l| l.strip_prefix("# TYPE "))
            .map(|l| l.split(' ').next().unwrap())
            .collect();
        families.dedup();
        assert_eq!(
            families,
            [
                "curvyo_connections",
                "curvyo_rooms",
                "curvyo_stored_bytes",
                "curvyo_refusals_total",
                "curvyo_nacks_total",
                "curvyo_logins_total",
                "curvyo_build_info"
            ]
        );
        let words: Vec<&str> = CONNECTION_WORDS
            .iter()
            .chain(&REFUSAL_WORDS)
            .chain(&NACK_WORDS)
            .chain(&LOGIN_WORDS)
            .copied()
            .chain([env!("CARGO_PKG_VERSION")])
            .collect();
        for line in text.lines().filter(|l| !l.starts_with('#')) {
            if let Some((_, rest)) = line.split_once("=\"") {
                let value = rest.split('"').next().unwrap();
                assert!(words.contains(&value), "{line}");
            }
        }
    }

    #[test]
    fn the_token_compares_whole() {
        assert!(same(b"abc", b"abc"));
        assert!(!same(b"abd", b"abc"));
        assert!(!same(b"ab", b"abc"));
        assert!(!same(b"", b"abc"));
    }
}
