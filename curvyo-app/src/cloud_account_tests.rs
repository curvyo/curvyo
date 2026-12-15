//! The host's side of the desktop sign-in (`specs/yccg-cloud` b3, criterion 40 a to f) against a
//! scripted cloud, the real loopback listener and a key file as the key store's test double.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use curvyo_account_core::app_signin::{Outcome, StartQuery, loopback_location, s256};
use curvyo_account_core::{Reference, Secret};
use curvyo_storage_io::{
    AccessToken, CloudTransport, CredentialError, CredentialStore, HttpError, Reply,
    forget_session, load_session, save_session,
};

use super::*;
use crate::cloud_signin::{Hooks, Progress, Word};

const ADDRESS: &str = "wss://cloud.lan:443";
const ORIGIN: &str = "https://cloud.lan";
const TOKEN: &str = "SENTINEL-bearer-token-0123456789abcdefghij";
const KEY: &str = "pw";

fn code() -> Secret {
    Secret([9; 32])
}

/// One request the scripted cloud saw.
#[derive(Debug, Clone)]
struct Req {
    method: &'static str,
    url: String,
    body: String,
    bearer: bool,
}

type Handler = dyn Fn(&Req) -> Result<Reply, HttpError> + Send + Sync;

struct Fake {
    handler: Box<Handler>,
    seen: Mutex<Vec<Req>>,
}

impl Fake {
    fn answer(&self, req: Req) -> Result<Reply, HttpError> {
        let reply = (self.handler)(&req);
        self.seen.lock().unwrap().push(req);
        reply
    }

    fn calls(&self) -> Vec<Req> {
        self.seen.lock().unwrap().clone()
    }
}

impl CloudTransport for Fake {
    fn get(
        &self,
        url: &str,
        bearer: Option<&AccessToken>,
        _: Duration,
    ) -> Result<Reply, HttpError> {
        self.answer(Req {
            method: "GET",
            url: url.to_owned(),
            body: String::new(),
            bearer: bearer.is_some(),
        })
    }

    fn post_json(
        &self,
        url: &str,
        body: &str,
        bearer: Option<&AccessToken>,
        _: Duration,
    ) -> Result<Reply, HttpError> {
        self.answer(Req {
            method: "POST",
            url: url.to_owned(),
            body: body.to_owned(),
            bearer: bearer.is_some(),
        })
    }
}

#[allow(clippy::unnecessary_wraps)] // the handlers answer with a `Result`, as the transport does
fn reply(status: u16, body: &str) -> Result<Reply, HttpError> {
    Ok(Reply {
        status,
        body: body.as_bytes().to_vec(),
    })
}

const WELL_KNOWN: &str = r#"{"name":"cloud","protocols":[4],"login":"optional"}"#;
const SIGNED_OUT: &str = r#"{"signed_in":false,"providers":[{"id":"keycloak","name":"Keycloak"}]}"#;
const SIGNED_IN: &str = r#"{"signed_in":true,"display_name":"Marc","provider_id":"keycloak","provider":"Keycloak","admin":"none"}"#;

/// A cloud with login `optional` that knows `TOKEN` and redeems `code()` with `verifier_ok`.
fn cloud(challenge: Challenge) -> Box<Handler> {
    Box::new(
        move |req| match (req.method, req.url.strip_prefix(ORIGIN).unwrap_or("?")) {
            ("GET", "/.well-known/curvyo-cloud") => reply(200, WELL_KNOWN),
            ("GET", "/api/me") if req.bearer => reply(200, SIGNED_IN),
            ("GET", "/api/me") => reply(200, SIGNED_OUT),
            ("POST", "/api/oidc/redeem") => {
                let body: Value = serde_json::from_str(&req.body).unwrap();
                let verifier = body["verifier"].as_str().unwrap();
                let fits = body["code"] == code().to_text().as_str()
                    && Some(s256(verifier)) == *challenge.lock().unwrap();
                if fits {
                    reply(200, &format!(r#"{{"token":"{TOKEN}"}}"#))
                } else {
                    reply(400, r#"{"error":"invalid"}"#)
                }
            }
            ("POST", "/api/ticket") => reply(200, r#"{"ticket":"t","account":"a"}"#),
            ("POST", "/api/signout" | "/api/signout-everywhere") => reply(200, r#"{"ok":true}"#),
            ("GET", "/api/sessions") => reply(200, r#"{"sessions":[]}"#),
            ("POST", "/api/sessions/revoke") => reply(200, r#"{"ok":true,"current":true}"#),
            _ => reply(404, ""),
        },
    )
}

struct Rig {
    host: CloudHost,
    fake: Arc<Fake>,
    dir: tempfile::TempDir,
}

fn rig_with(handler: Box<Handler>, limit: Duration, store: bool) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let fake = Arc::new(Fake {
        handler,
        seen: Mutex::default(),
    });
    let host = CloudHost::new(fake.clone(), limit);
    if store {
        let path = dir.path().to_path_buf();
        host.use_keys(Arc::new(move || CredentialStore::file(&path, KEY)));
    } else {
        host.use_keys(Arc::new(|| Err(CredentialError::NoKeychain)));
    }
    Rig { host, fake, dir }
}

impl Rig {
    fn store(&self) -> CredentialStore {
        CredentialStore::file(self.dir.path(), KEY).unwrap()
    }

    fn kept(&self) -> bool {
        load_session(&self.store(), ORIGIN).unwrap().is_some()
    }

    fn keep(&self) {
        save_session(&self.store(), ORIGIN, &AccessToken::parse(TOKEN).unwrap()).unwrap();
    }
}

/// What a fake browser did with the start address it was given.
#[derive(Default)]
struct Browser {
    opened: AtomicUsize,
    query: Mutex<Option<StartQuery>>,
    address: Mutex<String>,
    page: Mutex<String>,
}

/// Hooks whose "browser" answers the start the way the cloud does: it GETs the loopback with
/// `outcome`; `None` opens nothing and fails.
fn hooks(browser: &Arc<Browser>, challenge: &Challenge, outcome: Option<&'static str>) -> Hooks {
    let (browser, challenge) = (Arc::clone(browser), Arc::clone(challenge));
    Hooks {
        open: Box::new(move |address| {
            browser.opened.fetch_add(1, Ordering::SeqCst);
            *browser.address.lock().unwrap() = address.to_owned();
            let query = StartQuery::parse(address.split_once('?').unwrap().1).unwrap();
            *challenge.lock().unwrap() = Some(query.challenge);
            *browser.query.lock().unwrap() = Some(query.clone());
            let Some(outcome) = outcome else {
                return false;
            };
            let browser = Arc::clone(&browser);
            std::thread::spawn(move || {
                let word = match outcome {
                    "ok" => Outcome::Ok(&Secret([9; 32])),
                    "refused" => Outcome::Refused(Reference::parse("K7QD").unwrap()),
                    _ => Outcome::Incomplete,
                };
                let url = loopback_location(query.port, &query.state, "keycloak", &word);
                let target = url
                    .strip_prefix(&format!("http://127.0.0.1:{}", query.port))
                    .unwrap();
                browser.page.lock().unwrap().clear();
                let page = http_get(query.port, target);
                *browser.page.lock().unwrap() = page;
            });
            true
        }),
        back: Box::new(|| {}),
    }
}

fn http_get(port: u16, target: &str) -> String {
    use std::io::{Read, Write};
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(stream, "GET {target} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").unwrap();
    let mut text = String::new();
    let _ = stream.read_to_string(&mut text);
    text
}

/// The progress once it is no longer waiting.
fn settled(host: &CloudHost) -> Progress {
    let started = Instant::now();
    loop {
        let progress = host.sign_in_progress();
        if !matches!(progress, Progress::Waiting { .. })
            || started.elapsed() > Duration::from_secs(20)
        {
            return progress;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

type Challenge = Arc<Mutex<Option<[u8; 32]>>>;

fn new_cloud() -> (Challenge, Arc<Browser>) {
    (Arc::default(), Arc::default())
}

#[test]
fn a_sign_in_ends_with_a_bearer_in_the_key_store_and_no_secret_anywhere_else() {
    let (challenge, browser) = new_cloud();
    let rig = rig_with(cloud(challenge.clone()), WAIT_LIMIT, true);
    let mut answers = vec![serde_json::to_string(&rig.host.me(ADDRESS)).unwrap()];
    let first = rig
        .host
        .sign_in(ADDRESS, "keycloak", hooks(&browser, &challenge, Some("ok")));
    assert_eq!(first, Progress::Waiting { address: None });
    answers.push(serde_json::to_string(&first).unwrap());
    let done = settled(&rig.host);
    answers.push(serde_json::to_string(&done).unwrap());
    assert_eq!(done, Progress::done(Word::Ok, "keycloak"));
    assert!(rig.kept(), "criterion 40 c: the bearer is in the key store");
    assert_eq!(
        rig.host.sign_in_progress(),
        Progress::Idle,
        "an ending is read once"
    );

    // The browser's page says what happened, after the redeem settled.
    let page = browser.page.lock().unwrap().clone();
    assert!(page.starts_with("HTTP/1.1 200"), "{page}");
    assert!(page.contains("Signed in to cloud.lan. You can close this tab."));

    // The bearer now goes in `Authorization`, to this origin only.
    let me = rig.host.me(ADDRESS);
    assert!(matches!(&me, CloudMe::Cloud { ended: false, me, .. } if me.contains("Marc")));
    answers.push(serde_json::to_string(&me).unwrap());
    answers.push(serde_json::to_string(&rig.host.ticket(ADDRESS)).unwrap());
    answers.push(serde_json::to_string(&rig.host.account(ADDRESS)).unwrap());
    answers.push(serde_json::to_string(&rig.host.sessions(ADDRESS)).unwrap());
    let calls = rig.fake.calls();
    let with = |path: &str| {
        calls
            .iter()
            .filter(|c| c.url.ends_with(path) && c.bearer)
            .count()
    };
    assert!(with("/api/ticket") == 1 && with("/api/sessions") == 1 && with("/api/account") == 1);
    let redeem: Vec<_> = calls
        .iter()
        .filter(|c| c.url.ends_with("/redeem"))
        .collect();
    assert!(
        redeem.len() == 1 && !redeem[0].bearer,
        "the redeem carries no credential"
    );

    // Criterion 40 b, the app's side: no secret in any answer the web view gets, in any request
    // address, and the code, verifier and state only where the wire puts them.
    let query = browser.query.lock().unwrap().clone().unwrap();
    let body: Value = serde_json::from_str(&redeem[0].body).unwrap();
    let verifier = body["verifier"].as_str().unwrap().to_owned();
    let state = Secret(query.state).to_text();
    let secrets = [
        TOKEN.to_owned(),
        code().to_text(),
        verifier.clone(),
        state.clone(),
    ];
    for text in answers
        .iter()
        .chain(&[format!("{done:?}"), format!("{me:?}")])
    {
        for secret in &secrets {
            assert!(!text.contains(secret.as_str()), "{secret} in {text}");
        }
    }
    for call in &calls {
        for secret in &secrets {
            assert!(
                !call.url.contains(secret.as_str()),
                "{secret} in {}",
                call.url
            );
        }
    }
    assert!(
        !browser.address.lock().unwrap().contains(&verifier),
        "the verifier stays in the host"
    );
    assert_eq!(s256(&verifier), query.challenge);
}

#[test]
fn an_outcome_that_is_not_a_sign_in_is_told_with_the_same_sentence_and_keeps_nothing() {
    let (challenge, browser) = new_cloud();
    let rig = rig_with(cloud(challenge.clone()), WAIT_LIMIT, true);
    rig.host.sign_in(
        ADDRESS,
        "keycloak",
        hooks(&browser, &challenge, Some("refused")),
    );
    let Progress::Done {
        word,
        reference,
        provider,
        ..
    } = settled(&rig.host)
    else {
        panic!("not done");
    };
    assert_eq!(
        (word, reference.as_str(), provider.as_str()),
        (Word::Refused, "K7QD", "keycloak")
    );
    assert!(!rig.kept());
    let page = browser.page.lock().unwrap().clone();
    assert!(page.contains(
        "This cloud refused the sign-in. Ask your cloud admin and give the reference K7QD. You can close this tab."
    ));
}

#[test]
fn a_code_the_cloud_does_not_redeem_is_a_sign_in_that_did_not_complete() {
    let (challenge, browser) = new_cloud();
    let handler = Box::new(|req: &Req| {
        if req.url.ends_with("/redeem") {
            reply(400, r#"{"error":"invalid"}"#)
        } else if req.url.ends_with("/curvyo-cloud") {
            reply(200, WELL_KNOWN)
        } else {
            reply(200, SIGNED_OUT)
        }
    });
    let rig = rig_with(handler, WAIT_LIMIT, true);
    rig.host
        .sign_in(ADDRESS, "keycloak", hooks(&browser, &challenge, Some("ok")));
    assert_eq!(
        settled(&rig.host),
        Progress::done(Word::Incomplete, "keycloak")
    );
    assert!(!rig.kept());
    assert!(
        browser
            .page
            .lock()
            .unwrap()
            .contains("Sign-in did not complete. Try again. You can close this tab.")
    );
}

/// Hooks of a browser that opens and never answers.
fn quiet(browser: &Arc<Browser>) -> Hooks {
    let browser = Arc::clone(browser);
    Hooks {
        open: Box::new(move |address| {
            browser.opened.fetch_add(1, Ordering::SeqCst);
            *browser.query.lock().unwrap() =
                Some(StartQuery::parse(address.split_once('?').unwrap().1).unwrap());
            true
        }),
        back: Box::new(|| {}),
    }
}

fn port_of(browser: &Browser) -> u16 {
    browser.query.lock().unwrap().as_ref().unwrap().port
}

#[test]
fn cancel_closes_the_listener_and_keeps_nothing() {
    let (challenge, browser) = new_cloud();
    let rig = rig_with(cloud(challenge), WAIT_LIMIT, true);
    let first = rig.host.sign_in(ADDRESS, "keycloak", quiet(&browser));
    assert_eq!(first, Progress::Waiting { address: None });
    let port = port_of(&browser);
    assert!(std::net::TcpStream::connect(("127.0.0.1", port)).is_ok());
    rig.host.cancel_sign_in();
    assert!(
        std::net::TcpStream::connect(("127.0.0.1", port)).is_err(),
        "a later request is not answered"
    );
    assert_eq!(rig.host.sign_in_progress(), Progress::Idle);
    assert!(!rig.kept());
}

#[test]
fn a_second_press_while_one_waits_starts_none() {
    let (challenge, browser) = new_cloud();
    let rig = rig_with(cloud(challenge.clone()), WAIT_LIMIT, true);
    let first = rig.host.sign_in(ADDRESS, "keycloak", quiet(&browser));
    let again = rig
        .host
        .sign_in(ADDRESS, "keycloak", hooks(&browser, &challenge, Some("ok")));
    assert_eq!(again, first);
    assert_eq!(
        browser.opened.load(Ordering::SeqCst),
        1,
        "no second browser"
    );
    rig.host.cancel_sign_in();
}

#[test]
fn ten_minutes_without_an_answer_is_did_not_complete_and_closes_the_listener() {
    let (challenge, browser) = new_cloud();
    let rig = rig_with(cloud(challenge), Duration::from_millis(150), true);
    rig.host.sign_in(ADDRESS, "keycloak", quiet(&browser));
    assert_eq!(
        settled(&rig.host),
        Progress::done(Word::Incomplete, "keycloak")
    );
    assert!(std::net::TcpStream::connect(("127.0.0.1", port_of(&browser))).is_err());
    assert!(!rig.kept());
}

#[test]
fn no_key_store_refuses_the_sign_in_before_a_browser_opens() {
    let (challenge, browser) = new_cloud();
    let rig = rig_with(cloud(challenge.clone()), WAIT_LIMIT, false);
    let progress = rig
        .host
        .sign_in(ADDRESS, "keycloak", hooks(&browser, &challenge, Some("ok")));
    assert_eq!(progress, Progress::done(Word::NoKeyStore, "keycloak"));
    assert_eq!(browser.opened.load(Ordering::SeqCst), 0);
    assert!(
        !rig.dir.path().join(curvyo_storage_io::KEY_FILE).exists(),
        "never the key file"
    );
}

#[test]
fn when_no_browser_opens_the_start_address_is_shown_and_the_host_keeps_listening() {
    let (challenge, browser) = new_cloud();
    let rig = rig_with(cloud(challenge.clone()), WAIT_LIMIT, true);
    let progress = rig
        .host
        .sign_in(ADDRESS, "keycloak", hooks(&browser, &challenge, None));
    let Progress::Waiting {
        address: Some(address),
    } = progress
    else {
        panic!("{progress:?}");
    };
    assert!(address.starts_with("https://cloud.lan/api/oidc/start?provider=keycloak&app="));
    let query = StartQuery::parse(address.split_once('?').unwrap().1).unwrap();
    // The person opens it by hand: the cloud answers the loopback.
    let url = loopback_location(query.port, &query.state, "keycloak", &Outcome::Ok(&code()));
    let target = url
        .strip_prefix(&format!("http://127.0.0.1:{}", query.port))
        .unwrap();
    assert!(http_get(query.port, target).starts_with("HTTP/1.1 200"));
    assert_eq!(settled(&rig.host), Progress::done(Word::Ok, "keycloak"));
}

#[test]
fn a_session_the_cloud_ended_is_forgotten_and_said_once_until_the_next_sign_in() {
    let handler = Box::new(|req: &Req| {
        if req.url.ends_with("/curvyo-cloud") {
            reply(200, WELL_KNOWN)
        } else if req.bearer {
            reply(401, r#"{"error":"signed-out"}"#)
        } else {
            reply(200, SIGNED_OUT)
        }
    });
    let rig = rig_with(handler, WAIT_LIMIT, true);
    rig.keep();
    assert_eq!(rig.host.ticket(ADDRESS).status, 401);
    assert!(!rig.kept(), "the bearer is deleted at the 401");
    assert!(matches!(
        rig.host.me(ADDRESS),
        CloudMe::Cloud { ended: true, .. }
    ));
    rig.keep();
    assert!(matches!(
        rig.host.me(ADDRESS),
        CloudMe::Cloud { ended: true, .. }
    ));
    assert!(!rig.kept());
}

#[test]
fn sign_out_deletes_the_bearer_only_once_the_cloud_answered() {
    let offline = Arc::new(AtomicUsize::new(1));
    let flag = Arc::clone(&offline);
    let handler = Box::new(move |req: &Req| {
        if req.url.ends_with("/api/signout") || req.url.ends_with("/api/signout-everywhere") {
            return match flag.load(Ordering::SeqCst) {
                1 => Err(HttpError::Connection),
                2 => reply(500, ""),
                _ => reply(200, r#"{"ok":true}"#),
            };
        }
        reply(404, "")
    });
    let rig = rig_with(handler, WAIT_LIMIT, true);
    rig.keep();
    assert_eq!(rig.host.sign_out(ADDRESS, false), SignOut::Offline);
    assert!(rig.kept());
    offline.store(2, Ordering::SeqCst);
    assert_eq!(rig.host.sign_out(ADDRESS, true), SignOut::Failed);
    assert!(rig.kept());
    offline.store(3, Ordering::SeqCst);
    assert_eq!(rig.host.sign_out(ADDRESS, true), SignOut::Done);
    assert!(!rig.kept());
    let paths: Vec<_> = rig.fake.calls().iter().map(|c| c.url.clone()).collect();
    assert!(paths.iter().any(|p| p.ends_with("/api/signout-everywhere")));
}

#[test]
fn revoking_this_devices_own_session_forgets_the_bearer_and_another_leaves_it() {
    let current = Arc::new(AtomicUsize::new(0));
    let flag = Arc::clone(&current);
    let handler = Box::new(move |_: &Req| {
        reply(
            200,
            &format!(
                r#"{{"ok":true,"current":{}}}"#,
                flag.load(Ordering::SeqCst) == 1
            ),
        )
    });
    let rig = rig_with(handler, WAIT_LIMIT, true);
    rig.keep();
    assert_eq!(rig.host.revoke(ADDRESS, "0123456789abcdef").status, 200);
    assert!(rig.kept());
    let sent = rig.fake.calls();
    assert_eq!(sent[0].body, r#"{"id":"0123456789abcdef"}"#);
    current.store(1, Ordering::SeqCst);
    assert_eq!(rig.host.revoke(ADDRESS, "0123456789abcdef").status, 200);
    assert!(!rig.kept());
}

#[test]
fn the_block_shows_only_for_a_login_cloud_at_the_rows_own_host() {
    let seen_other = Arc::new(Mutex::new(Vec::<String>::new()));
    let log = Arc::clone(&seen_other);
    let handler = Box::new(move |req: &Req| {
        log.lock().unwrap().push(req.url.clone());
        if req.url.ends_with("/curvyo-cloud") {
            let public = if req.url.starts_with("https://same.lan") {
                r#","public_url":"https://same.lan:8443""#
            } else if req.url.starts_with("https://moved.lan") {
                r#","public_url":"https://elsewhere.example""#
            } else {
                ""
            };
            let login = if req.url.starts_with("https://off.lan") {
                "off"
            } else {
                "required"
            };
            return reply(
                200,
                &format!(r#"{{"name":"c","protocols":[4],"login":"{login}"{public}}}"#),
            );
        }
        reply(200, SIGNED_OUT)
    });
    let rig = rig_with(handler, WAIT_LIMIT, true);
    assert!(
        matches!(rig.host.me("wss://cloud.lan"), CloudMe::Cloud { ref login, ref shown, .. } if login == "required" && shown == "cloud.lan")
    );
    assert!(
        matches!(rig.host.me("wss://off.lan"), CloudMe::None),
        "login off: no block"
    );
    assert_eq!(
        rig.host.me("ws://cloud.lan:8787"),
        CloudMe::None,
        "a plain address"
    );
    assert_eq!(rig.host.me("not an address"), CloudMe::None);
    assert!(
        matches!(rig.host.me("wss://same.lan"), CloudMe::Cloud { .. }),
        "same host, other port"
    );
    assert_eq!(
        rig.host.me("wss://moved.lan"),
        CloudMe::None,
        "another host: no block"
    );
    assert!(
        seen_other
            .lock()
            .unwrap()
            .iter()
            .all(|u| u.starts_with("https://")),
        "nothing in the clear"
    );
    // The API of the `same.lan` row is the public URL's origin.
    rig.host.ticket("wss://same.lan");
    let ticket = rig
        .fake
        .calls()
        .into_iter()
        .find(|c| c.url.ends_with("/api/ticket"));
    assert!(ticket.is_none(), "no bearer, no request");
    save_session(
        &rig.store(),
        "https://same.lan:8443",
        &AccessToken::parse(TOKEN).unwrap(),
    )
    .unwrap();
    rig.host.ticket("wss://same.lan");
    let ticket = rig
        .fake
        .calls()
        .into_iter()
        .find(|c| c.url.ends_with("/api/ticket"))
        .unwrap();
    assert_eq!(ticket.url, "https://same.lan:8443/api/ticket");
    // A bearer of one cloud is never sent to another.
    assert_eq!(rig.host.ticket("wss://cloud.lan").status, 401);
    forget_session(&rig.store(), "https://same.lan:8443").unwrap();
}

#[test]
fn no_cloud_module_of_the_host_or_the_storage_crate_logs() {
    let sources = [
        include_str!("cloud_account.rs"),
        include_str!("cloud_signin.rs"),
        include_str!("cloud_signin_listener.rs"),
        include_str!("../../curvyo-storage-io/src/cloud_http.rs"),
        include_str!("../../curvyo-storage-io/src/cloud_session.rs"),
    ];
    for source in sources {
        let production = source.split("#[cfg(test)]").next().unwrap();
        for banned in [
            "println!",
            "eprintln!",
            "dbg!",
            "log::",
            "tracing::",
            "print!(",
            "write!(std",
        ] {
            assert!(!production.contains(banned), "{banned}");
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Criterion 40 a to d, the points the tests above do not prove (tester, b3).
// ---------------------------------------------------------------------------------------------

/// All bytes of the files directly in `dir`.
fn every_file_of(dir: &std::path::Path) -> Vec<u8> {
    let mut all = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_file() {
            all.extend(std::fs::read(&path).unwrap());
        }
    }
    all
}

/// A sign-in that ended with a session, in a rig with a key store.
fn a_signed_in_rig(challenge: &Challenge, browser: &Arc<Browser>) -> Rig {
    let rig = rig_with(cloud(challenge.clone()), WAIT_LIMIT, true);
    rig.host
        .sign_in(ADDRESS, "keycloak", hooks(browser, challenge, Some("ok")));
    assert_eq!(settled(&rig.host), Progress::done(Word::Ok, "keycloak"));
    rig
}

/// Criterion 40 a: the listener answers on `127.0.0.1` and not on this machine's LAN address.
#[test]
fn c40a_the_listener_answers_on_loopback_only_and_not_on_the_lan_address() {
    let (challenge, browser) = new_cloud();
    let rig = rig_with(cloud(challenge), WAIT_LIMIT, true);
    rig.host.sign_in(ADDRESS, "keycloak", quiet(&browser));
    let port = port_of(&browser);
    assert!(std::net::TcpStream::connect(("127.0.0.1", port)).is_ok());
    // The address this machine would send from; connecting a UDP socket sends nothing.
    let lan = std::net::UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| {
            s.connect("192.0.2.1:9")?;
            s.local_addr()
        })
        .map(|a| a.ip());
    match lan {
        Ok(ip) if !ip.is_loopback() && !ip.is_unspecified() => assert!(
            std::net::TcpStream::connect((ip, port)).is_err(),
            "the listener answers on {ip}"
        ),
        _ => {}
    }
    rig.host.cancel_sign_in();
    let source = include_str!("cloud_signin_listener.rs");
    assert!(source.contains("Ipv4Addr::LOCALHOST"));
    assert!(!source.contains("UNSPECIFIED") && !source.contains("0.0.0.0"));
}

/// Criterion 40 a and d: a request that is not this sign-in's gets 404 and the sign-in goes on.
#[test]
fn c40ad_a_request_that_is_not_this_sign_ins_gets_404_and_the_sign_in_goes_on() {
    let (challenge, browser) = new_cloud();
    let rig = rig_with(cloud(challenge), WAIT_LIMIT, true);
    rig.host.sign_in(ADDRESS, "keycloak", quiet(&browser));
    let port = port_of(&browser);
    let other = http_get(
        port,
        "/curvyo-signin?state=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA&outcome=ok&provider=keycloak&code=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
    );
    assert!(other.starts_with("HTTP/1.1 404"), "{other}");
    assert!(
        matches!(rig.host.sign_in_progress(), Progress::Waiting { .. }),
        "a request that is not this sign-in's ended it"
    );
    rig.host.cancel_sign_in();
}

/// Criterion 40 b: after the one answer the listener is closed; the page the browser gets and
/// the key file hold neither the token, the verifier nor the code.
#[test]
fn c40b_after_the_one_answer_the_listener_is_closed_and_the_page_and_key_file_hold_no_secret() {
    let (challenge, browser) = new_cloud();
    let rig = a_signed_in_rig(&challenge, &browser);
    let port = port_of(&browser);
    assert!(
        std::net::TcpStream::connect(("127.0.0.1", port)).is_err(),
        "a second request is answered"
    );
    let verifier = rig
        .fake
        .calls()
        .iter()
        .find(|c| c.url.ends_with("/redeem"))
        .map(|c| {
            serde_json::from_str::<Value>(&c.body).unwrap()["verifier"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .unwrap();
    let page = browser.page.lock().unwrap().clone();
    for secret in [TOKEN, verifier.as_str(), code().to_text().as_str()] {
        assert!(!page.contains(secret), "{secret} in the page");
    }
    let bytes = every_file_of(rig.dir.path());
    assert!(
        !bytes.windows(TOKEN.len()).any(|w| w == TOKEN.as_bytes()),
        "the bearer is in a file of the key store in the clear"
    );
    assert!(
        !bytes
            .windows(verifier.len())
            .any(|w| w == verifier.as_bytes()),
        "the verifier is in a file"
    );
}

/// Criterion 40 c: after an app restart the block is signed in without a new login.
#[test]
fn c40c_after_a_restart_the_block_is_still_signed_in_without_a_new_login() {
    let (challenge, browser) = new_cloud();
    let rig = a_signed_in_rig(&challenge, &browser);
    let path = rig.dir.path().to_path_buf();
    let restarted = CloudHost::new(rig.fake.clone(), WAIT_LIMIT);
    restarted.use_keys(Arc::new(move || CredentialStore::file(&path, KEY)));
    match restarted.me(ADDRESS) {
        CloudMe::Cloud { ended, me, .. } => {
            assert!(!ended, "the session was forgotten at the restart");
            assert!(me.contains("Marc"), "{me}");
        }
        CloudMe::None => panic!("no block after a restart"),
    }
}

/// Criterion 40 c: without a key store the app says so and stays signed out.
#[test]
fn c40c_without_a_key_store_the_app_says_so_and_stays_signed_out() {
    let (challenge, browser) = new_cloud();
    let rig = rig_with(cloud(challenge.clone()), WAIT_LIMIT, false);
    let progress = rig
        .host
        .sign_in(ADDRESS, "keycloak", hooks(&browser, &challenge, Some("ok")));
    assert_eq!(progress, Progress::done(Word::NoKeyStore, "keycloak"));
    assert_eq!(browser.opened.load(Ordering::SeqCst), 0);
    match rig.host.me(ADDRESS) {
        CloudMe::Cloud { ended, me, .. } => {
            assert!(!ended);
            assert!(me.contains("\"signed_in\":false"), "{me}");
        }
        CloudMe::None => panic!("the block is missing on a login cloud"),
    }
}

/// Criterion 40 d: the wait is ten minutes, the life of the server's sign-in transaction.
#[test]
fn c40d_the_sign_in_waits_ten_minutes() {
    assert_eq!(WAIT_LIMIT, Duration::from_secs(600));
}

#[test]
fn the_host_of_an_origin_is_the_whole_bracketed_ipv6_literal_compared_in_lower_case() {
    assert_eq!(host_of("https://cloud.lan"), "cloud.lan");
    assert_eq!(host_of("https://cloud.lan:8443"), "cloud.lan");
    assert_ne!(
        host_of("https://[2001:db8::1]"),
        host_of("https://[2001:db8::2]")
    );
    assert_eq!(host_of("https://[2001:db8::1]"), "[2001:db8::1]");
    assert_eq!(host_of("https://[2001:db8::1]:8443"), "[2001:db8::1]");
    assert_eq!(
        host_of("https://[2001:DB8::1]:8443"),
        host_of("https://[2001:db8::1]")
    );
    assert_ne!(
        host_of("https://[2001:db8::1]:8443"),
        host_of("https://[2001:db8::2]:8443")
    );
    assert_eq!(
        host_of("https://Cloud.LAN"),
        host_of("https://cloud.lan:443")
    );
}
