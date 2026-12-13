//! `specs/yccg-cloud` criterion 5 for the app's side: what the list and the confirm do and never
//! do, against counting local servers and fed events (the app is a binary crate, so these live
//! here).

use std::io::Read;
use std::net::TcpListener;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use super::*;

const CLOUD: &str = r#"{"name":"Workshop","protocols":[1,4],"login":"off"}"#;

fn answer(body: &str) -> impl FnOnce(&str) -> Result<Vec<u8>, HttpError> + '_ {
    move |_| Ok(body.as_bytes().to_vec())
}

/// The request goes to the cloud's own well-known path over https, with the port written out.
#[test]
fn the_confirm_reads_the_well_known_document_of_that_address() {
    let mut asked = String::new();
    let confirmed = confirm("https://cloud.lan", |url| {
        url.clone_into(&mut asked);
        Ok(CLOUD.as_bytes().to_vec())
    });
    assert_eq!(asked, "https://cloud.lan:443/.well-known/curvyo-cloud");
    assert_eq!(
        confirmed,
        Confirmed::Ok {
            url: "https://cloud.lan:443".into(),
            taken_over: false
        }
    );
}

/// A different public URL that passes the rule is taken over; one that does not is ignored.
#[test]
fn another_public_url_is_taken_over_only_when_it_passes_the_rule() {
    let other = r#"{"name":"W","protocols":[4],"public_url":"https://cloud.example.org"}"#;
    assert_eq!(
        confirm("https://cloud.lan", answer(other)),
        Confirmed::Ok {
            url: "https://cloud.example.org:443".into(),
            taken_over: true
        }
    );
    for bad in [
        "http://cloud.example.org",
        "ws://cloud.lan",
        "https://cloud.example.org/curvyo",
        "http://localhost:8787",
    ] {
        let body = format!(r#"{{"name":"W","protocols":[4],"public_url":"{bad}"}}"#);
        assert_eq!(
            confirm("https://cloud.lan", answer(&body)),
            Confirmed::Ok {
                url: "https://cloud.lan:443".into(),
                taken_over: false
            },
            "{bad}"
        );
    }
    let same = r#"{"name":"W","protocols":[4],"public_url":"https://CLOUD.lan:443"}"#;
    assert_eq!(
        confirm("https://cloud.lan", answer(same)),
        Confirmed::Ok {
            url: "https://cloud.lan:443".into(),
            taken_over: false
        }
    );
}

/// A plain address is refused before the request function is called.
#[test]
fn a_plain_address_is_refused_before_any_request() {
    for plain in [
        "http://cloud.lan",
        "http://localhost:8787",
        "ws://cloud.lan:8787",
        "wss://cloud.lan",
        "cloud.lan",
        "https://user@cloud.lan",
        "https://cloud.lan/path",
        "",
    ] {
        let confirmed = confirm(plain, |_| panic!("a request was made for {plain:?}"));
        assert_eq!(confirmed, Confirmed::Plain, "{plain:?}");
    }
}

#[test]
fn the_failures_are_told_apart() {
    let get = |result: Result<Vec<u8>, HttpError>| confirm("https://cloud.lan", move |_| result);
    assert_eq!(get(Err(HttpError::Connection)), Confirmed::Unreachable);
    // A server that answers 16 KiB or more is not a cloud: nothing to try again.
    assert_eq!(get(Err(HttpError::TooLarge)), Confirmed::NotACloud);
    assert_eq!(get(Err(HttpError::Status(502))), Confirmed::Unreachable);
    assert_eq!(get(Err(HttpError::Status(404))), Confirmed::NotACloud);
    assert_eq!(get(Err(HttpError::Redirect)), Confirmed::NotACloud);
    for body in [
        "<html>",
        "{}",
        r#"{"name":"x"}"#,
        r#"{"protocols":[1]}"#,
        "[]",
    ] {
        assert_eq!(
            get(Ok(body.as_bytes().to_vec())),
            Confirmed::NotACloud,
            "{body}"
        );
    }
}

/// A counting local server: it sees no connection while clouds are listed and none for a plain
/// address, and what the real transport sends to an `https` address is a TLS hello, never a
/// plain HTTP request.
#[test]
fn nothing_is_sent_before_the_confirm_and_never_a_plain_request() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let connections = Arc::new(AtomicUsize::new(0));
    let first_bytes = Arc::new(Mutex::new(Vec::new()));
    let (count, seen) = (Arc::clone(&connections), Arc::clone(&first_bytes));
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            count.fetch_add(1, Ordering::SeqCst);
            let mut buffer = [0_u8; 16];
            let n = stream.read(&mut buffer).unwrap_or(0);
            seen.lock().unwrap().extend_from_slice(&buffer[..n]);
            // Dropped: not a TLS server.
        }
    });
    // Listing: the entries of an announcement pointing at the server are only data.
    #[cfg(target_os = "linux")]
    {
        use curvyo_connector_core::dns_sd::Roster;
        use curvyo_dnssd_io::{Event, Record};
        let state = Mutex::new(Found::started());
        let mut roster = Roster::default();
        let txt = |url: &str| {
            vec![
                b"txtvers=1".to_vec(),
                b"proto=4".to_vec(),
                format!("name=Plain {url}").into_bytes(),
                format!("url={url}").into_bytes(),
            ]
        };
        for (n, url) in [
            format!("http://127.0.0.1:{port}"),
            format!("https://127.0.0.1:{port}"),
        ]
        .iter()
        .enumerate()
        {
            search::apply(
                &state,
                &mut roster,
                Event::Found {
                    label: format!("c{n}"),
                    protocol: 0,
                    interface: 1,
                    record: Record {
                        ip: "127.0.0.1".into(),
                        port,
                        txt: txt(url),
                        local: false,
                    },
                },
            );
        }
        assert_eq!(state.lock().unwrap().entries.len(), 2);
    }
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(connections.load(Ordering::SeqCst), 0, "before the confirm");
    // The confirm of a plain address makes no connection.
    let transport = UreqTransport::default();
    let plain = confirm(&format!("http://127.0.0.1:{port}"), |url| {
        transport.get_once(url, WELL_KNOWN_MAX)
    });
    assert_eq!(plain, Confirmed::Plain);
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(connections.load(Ordering::SeqCst), 0, "a plain address");
    // The confirm of an https address connects, and what it sends is TLS.
    let secure = confirm(&format!("https://127.0.0.1:{port}"), |url| {
        transport.get_once(url, WELL_KNOWN_MAX)
    });
    assert_eq!(secure, Confirmed::Unreachable);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while first_bytes.lock().unwrap().is_empty() {
        assert!(std::time::Instant::now() < until, "no bytes seen");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let seen = first_bytes.lock().unwrap().clone();
    assert_eq!(connections.load(Ordering::SeqCst), 1);
    assert_eq!(seen[0], 0x16, "a TLS handshake record, not {seen:?}");
    assert!(!seen.starts_with(b"GET "));
}

/// Exactly one GET of the well-known path, of the listed address only, through a function that
/// takes nothing but a URL: no header, no cookie, no credentials, no token can be added.
#[test]
fn the_confirm_makes_exactly_one_get_with_no_credentials() {
    let mut asked = Vec::new();
    let confirmed = confirm("https://cloud.lan:8443", |url| {
        asked.push(url.to_owned());
        Ok(CLOUD.as_bytes().to_vec())
    });
    assert!(matches!(confirmed, Confirmed::Ok { .. }));
    assert_eq!(asked, ["https://cloud.lan:8443/.well-known/curvyo-cloud"]);
    assert!(!asked[0].contains('@'), "no user information");
    assert!(!asked[0].contains(['?', '#']), "no query, no fragment");
}

/// A redirect is an error of the transport and is never followed by the confirm: still one call.
#[test]
fn a_redirect_is_not_followed() {
    let mut calls = 0;
    let confirmed = confirm("https://cloud.lan", |_| {
        calls += 1;
        Err(HttpError::Redirect)
    });
    assert_eq!(confirmed, Confirmed::NotACloud);
    assert_eq!(calls, 1);
}

/// An oversized, wrong-type, redirecting or control-character answer ends in a fixed outcome,
/// after one call, and a refused URL in it is never asked for.
#[test]
fn a_hostile_answer_never_causes_a_plain_request() {
    let mut calls = Vec::new();
    let hostile: [Result<Vec<u8>, HttpError>; 9] = [
        Err(HttpError::TooLarge),
        Err(HttpError::Redirect),
        Ok(b"<html>".to_vec()),
        Ok(vec![0xff, 0xfe, 0x00]),
        Ok(
            b"{\"name\":\"\\u202Ew\\n\",\"protocols\":[4],\"public_url\":\"http://evil.lan\"}"
                .to_vec(),
        ),
        Ok(b"{\"name\":\"x\",\"protocols\":[4],\"public_url\":\"http://evil.lan\\n\"}".to_vec()),
        Ok(b"{\"name\":\"x\",\"protocols\":[4],\"public_url\":\"https://u@evil.lan\"}".to_vec()),
        Ok(b"{\"name\":\"x\",\"protocols\":[4],\"public_url\":\"ws://evil.lan\"}".to_vec()),
        Ok(b"{\"name\":\"x\",\"protocols\":[4],\"public_url\":7}".to_vec()),
    ];
    for answer in hostile {
        calls.clear();
        let mut answer = Some(answer);
        let confirmed = confirm("https://cloud.lan", |url| {
            calls.push(url.to_owned());
            answer.take().unwrap()
        });
        assert!(
            matches!(
                confirmed,
                Confirmed::NotACloud
                    | Confirmed::Ok {
                        taken_over: false,
                        ..
                    }
            ),
            "{confirmed:?}"
        );
        assert_eq!(calls, ["https://cloud.lan:443/.well-known/curvyo-cloud"]);
        if let Confirmed::Ok { url, .. } = confirmed {
            assert_eq!(url, "https://cloud.lan:443", "the confirmed address stays");
        }
    }
}

/// Only an address that passes the rule is taken over, and then it is the rule's own form.
#[test]
fn only_an_address_that_passes_the_rule_is_taken_over() {
    for (given, taken) in [
        (
            "https://cloud.example.org",
            Some("https://cloud.example.org:443"),
        ),
        (
            "https://cloud.example.org:8443",
            Some("https://cloud.example.org:8443"),
        ),
        ("http://cloud.example.org", None),
        ("https://cloud.example.org/x", None),
        ("https://u:p@cloud.example.org", None),
        ("wss://cloud.example.org", None),
        ("cloud.example.org", None),
    ] {
        let body = format!(r#"{{"name":"W","protocols":[4],"public_url":"{given}"}}"#);
        let expected = taken.map_or(
            Confirmed::Ok {
                url: "https://cloud.lan:443".into(),
                taken_over: false,
            },
            |url| Confirmed::Ok {
                url: url.into(),
                taken_over: true,
            },
        );
        assert_eq!(
            confirm("https://cloud.lan", answer(&body)),
            expected,
            "{given}"
        );
    }
}

/// A `public_url` in the answer that the rule refuses leaves the confirmed address in place and
/// no byte goes to it: a counting server that is that refused address sees no connection, while
/// the confirm runs and while the confirmed address is used for the request.
#[test]
fn a_refused_public_url_gets_no_byte_and_the_confirmed_address_stays() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let connections = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&connections);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            if stream.is_err() {
                return;
            }
            count.fetch_add(1, Ordering::SeqCst);
        }
    });
    for refused in [
        format!("http://127.0.0.1:{port}"),
        format!("https://127.0.0.1:{port}/curvyo"),
        format!("ws://127.0.0.1:{port}"),
    ] {
        let body = format!(r#"{{"name":"W","protocols":[4],"public_url":"{refused}"}}"#);
        let mut asked = Vec::new();
        let confirmed = confirm("https://cloud.lan", |url| {
            asked.push(url.to_owned());
            Ok(body.clone().into_bytes())
        });
        assert_eq!(
            confirmed,
            Confirmed::Ok {
                url: "https://cloud.lan:443".into(),
                taken_over: false
            },
            "{refused}"
        );
        assert_eq!(asked.len(), 1, "{refused}");
    }
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(
        connections.load(Ordering::SeqCst),
        0,
        "no byte to a refused address"
    );
}

/// The confirm holds no stored address and writes nothing: it answers one value, whose only
/// address is the one to use, so a stored group or workspace address cannot be rewritten by it
/// (the frontend's `setServer` writes the one share-server setting, only after the maker's
/// confirm).
#[test]
fn a_stored_address_is_never_rewritten() {
    let answer = confirm("https://cloud.lan", answer(CLOUD));
    let json = serde_json::to_value(&answer).unwrap();
    let mut keys: Vec<&str> = json
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(keys, ["kind", "takenOver", "url"]);
    for other in [
        Confirmed::Plain,
        Confirmed::Unreachable,
        Confirmed::NotACloud,
    ] {
        let json = serde_json::to_value(&other).unwrap();
        assert_eq!(json.as_object().unwrap().len(), 1, "only the kind: {json}");
    }
}

#[cfg(target_os = "linux")]
mod roster {
    use curvyo_connector_core::dns_sd::Roster;
    use curvyo_dnssd_io::{BrowseError, Event, Record};

    use super::super::{Found, search};
    use super::Mutex;

    fn found(label: &str, interface: i32, txt: &[&str]) -> Event {
        Event::Found {
            label: label.to_owned(),
            protocol: 0,
            interface,
            record: Record {
                ip: "192.168.1.5".into(),
                port: 443,
                txt: txt.iter().map(|t| t.as_bytes().to_vec()).collect(),
                local: false,
            },
        }
    }

    /// One row per instance whatever the interfaces, sorted by name; a cloud with no url or
    /// another `txtvers` is not listed; a missing name is the label.
    #[test]
    fn the_list_is_one_row_per_cloud_sorted_by_name() {
        let state = Mutex::new(Found::started());
        let mut roster = Roster::default();
        let events = [
            found("b", 1, &["txtvers=1", "name=Zeta", "url=https://z.lan"]),
            found("b", 2, &["txtvers=1", "name=Zeta", "url=https://z.lan"]),
            found("a", 1, &["txtvers=1", "url=https://a.lan:8443"]),
            found("c", 1, &["txtvers=1", "name=NoUrl"]),
            found("d", 1, &["txtvers=2", "name=Future", "url=https://d.lan"]),
        ];
        for event in events {
            search::apply(&state, &mut roster, event);
        }
        let entries = state.lock().unwrap().entries.clone();
        let listed: Vec<(&str, &str)> = entries
            .iter()
            .map(|e| (e.name.as_str(), e.url.as_str()))
            .collect();
        assert_eq!(
            listed,
            [("Zeta", "https://z.lan"), ("a", "https://a.lan:8443")]
        );
        search::apply(
            &state,
            &mut roster,
            Event::Removed {
                label: "b".into(),
                protocol: 0,
                interface: 1,
            },
        );
        assert_eq!(state.lock().unwrap().entries.len(), 2, "still seen on 2");
        search::apply(&state, &mut roster, Event::AllForNow);
        assert!(!state.lock().unwrap().searching);
        search::apply(
            &state,
            &mut roster,
            Event::Failed(BrowseError::AvahiNotRunning),
        );
        let failed = state.lock().unwrap().clone();
        assert!(!failed.available && failed.entries.is_empty());
        assert_eq!(failed.reason.as_deref(), Some("Avahi is not running"));
    }

    /// A name from the network loses control and bidi characters before it is listed; with
    /// nothing left the label (cleaned the same way) is the name, else the address.
    #[test]
    fn a_listed_name_is_plain_text() {
        let state = Mutex::new(Found::started());
        let mut roster = Roster::default();
        let events = [
            found(
                "a",
                1,
                &["txtvers=1", "name=Work\u{202E}shop\n", "url=https://a.lan"],
            ),
            found(
                "b",
                1,
                &["txtvers=1", "name=\u{202E}\n", "url=https://b.lan"],
            ),
            found("c\u{202E}d", 1, &["txtvers=1", "url=https://c.lan"]),
            found("\u{202E}", 1, &["txtvers=1", "url=https://e.lan"]),
        ];
        for event in events {
            search::apply(&state, &mut roster, event);
        }
        let entries = state.lock().unwrap().entries.clone();
        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["Workshop", "b", "cd", "https://e.lan"]);
    }
}
