//! A test `OpenID` provider on `127.0.0.1:0` (plan task B1.6): discovery, key set, authorization
//! (it approves at once), token endpoint with the checks of a real one (client authentication,
//! code, PKCE S256, redirect URI). Every answer is scriptable; every secret it issues or sees is
//! kept, so a test can search the cloud's data and logs for it.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use ring::digest::{SHA256, digest};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

use super::oidc_tokens::{Key, Signing};

pub const CLIENT_ID: &str = "curvyo";
pub const CLIENT_SECRET: &str = "test-client-secret-7f3a";

/// What the `iss` parameter of the redirect says (RFC 9207).
#[derive(Clone)]
pub enum IssParam {
    Absent,
    Issuer,
    Other(String),
}

/// Who signs in, as the ID token's claims say.
#[derive(Clone)]
pub struct Who {
    pub sub: String,
    pub name: String,
    pub email: Option<String>,
    pub email_verified: bool,
    pub groups: Vec<String>,
}

impl Who {
    pub fn new(sub: &str, name: &str) -> Self {
        Self {
            sub: sub.to_owned(),
            name: name.to_owned(),
            email: Some(format!("{name}@example.org")),
            email_verified: true,
            groups: Vec::new(),
        }
    }
}

type Mutator = Arc<dyn Fn(&mut Value) + Send + Sync>;

/// Everything a test can change about the provider's answers.
#[derive(Clone)]
pub struct Script {
    pub who: Who,
    pub issuer_in_document: Option<String>,
    pub authorization_endpoint: Option<String>,
    pub announce_iss: bool,
    pub iss_param: IssParam,
    /// The keys `/jwks` serves, as (kid, key).
    pub keys: Vec<(String, Key)>,
    pub signing: Signing,
    pub claims: Option<Mutator>,
    pub approve: bool,
    pub discovery_status: u16,
    pub token_delay: Duration,
    pub token_status: Option<u16>,
}

impl Default for Script {
    fn default() -> Self {
        Self {
            who: Who::new("subject-1", "ada"),
            issuer_in_document: None,
            authorization_endpoint: None,
            announce_iss: false,
            iss_param: IssParam::Absent,
            keys: vec![("a".to_owned(), Key::RsaA)],
            signing: Signing::default(),
            claims: None,
            approve: true,
            discovery_status: 200,
            token_delay: Duration::ZERO,
            token_status: None,
        }
    }
}

struct Code {
    /// Whether the request asked to be signed in again (`max_age`): a real provider then adds the
    /// `auth_time` claim.
    max_age: Option<String>,
    nonce: String,
    challenge: String,
    redirect_uri: String,
    used: bool,
}

struct Inner {
    base: String,
    script: Script,
    codes: HashMap<String, Code>,
    hits: HashMap<String, usize>,
    /// The query of every authorization request, as the provider read it.
    authorizations: Vec<HashMap<String, String>>,
    secrets: Vec<String>,
    counter: u64,
}

/// A running test provider.
pub struct Provider {
    pub addr: SocketAddr,
    inner: Arc<Mutex<Inner>>,
    task: Option<JoinHandle<()>>,
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn reply(status: u16, content_type: &str, body: String) -> Response {
    (
        StatusCode::from_u16(status).unwrap(),
        [("content-type", content_type.to_owned())],
        body,
    )
        .into_response()
}

impl Provider {
    pub async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let inner = Arc::new(Mutex::new(Inner {
            base: format!("http://{addr}"),
            script: Script::default(),
            codes: HashMap::new(),
            hits: HashMap::new(),
            authorizations: Vec::new(),
            secrets: Vec::new(),
            counter: 0,
        }));
        let mut provider = Self {
            addr,
            inner,
            task: None,
        };
        provider.serve(listener);
        provider
    }

    fn serve(&mut self, listener: TcpListener) {
        let app = Router::new()
            .fallback(handle)
            .with_state(Arc::clone(&self.inner));
        self.task = Some(tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        }));
    }

    /// The issuer: the provider's own address.
    pub fn issuer(&self) -> String {
        format!("http://{}", self.addr)
    }

    pub fn script(&self, change: impl FnOnce(&mut Script)) {
        change(&mut self.inner.lock().unwrap().script);
    }

    /// How often `path` was requested.
    pub fn hits(&self, path: &str) -> usize {
        self.inner
            .lock()
            .unwrap()
            .hits
            .get(path)
            .copied()
            .unwrap_or(0)
    }

    /// The query of every authorization request so far (`prompt`, `max_age` among its keys).
    pub fn authorizations(&self) -> Vec<HashMap<String, String>> {
        self.inner.lock().unwrap().authorizations.clone()
    }

    /// Every code, token, state, nonce and verifier the provider issued or saw.
    pub fn secrets(&self) -> Vec<String> {
        self.inner.lock().unwrap().secrets.clone()
    }

    /// Stops listening: connections are refused until [`Provider::restart`].
    pub async fn stop(&mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
            let _ = task.await;
        }
    }

    /// Listens again on the same address, with the same script.
    pub async fn restart(&mut self) {
        for _ in 0..100 {
            if let Ok(listener) = TcpListener::bind(self.addr).await {
                self.serve(listener);
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("the provider's port stays taken");
    }
}

fn form(text: &str) -> HashMap<String, String> {
    form_urlencoded::parse(text.as_bytes())
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect()
}

async fn handle(
    State(inner): State<Arc<Mutex<Inner>>>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let path = uri.path().to_owned();
    inner
        .lock()
        .unwrap()
        .hits
        .entry(path.clone())
        .and_modify(|n| *n += 1)
        .or_insert(1);
    match (method.as_str(), path.as_str()) {
        ("GET", "/.well-known/openid-configuration") => discovery(&inner),
        ("GET", "/jwks") => jwks(&inner),
        ("GET", "/authorize") => authorize(&inner, uri.query().unwrap_or_default()),
        ("POST", "/token") => token(&inner, &headers, &String::from_utf8_lossy(&body)).await,
        _ => reply(404, "text/plain", "no".to_owned()),
    }
}

fn discovery(inner: &Mutex<Inner>) -> Response {
    let i = inner.lock().unwrap();
    let base = &i.base;
    let s = &i.script;
    if s.discovery_status != 200 {
        return reply(s.discovery_status, "text/plain", "down".to_owned());
    }
    let document = json!({
        "issuer": s.issuer_in_document.clone().unwrap_or_else(|| base.clone()),
        "authorization_endpoint": s.authorization_endpoint.clone().unwrap_or_else(|| format!("{base}/authorize")),
        "token_endpoint": format!("{base}/token"),
        "jwks_uri": format!("{base}/jwks"),
        "response_types_supported": ["code"],
        "subject_types_supported": ["public"],
        "id_token_signing_alg_values_supported": ["RS256", "ES256"],
        "token_endpoint_auth_methods_supported": ["client_secret_basic"],
        "authorization_response_iss_parameter_supported": s.announce_iss,
    });
    reply(200, "application/json", document.to_string())
}

fn jwks(inner: &Mutex<Inner>) -> Response {
    let i = inner.lock().unwrap();
    let keys: Vec<Value> = i
        .script
        .keys
        .iter()
        .map(|(kid, key)| key.jwk(kid))
        .collect();
    reply(200, "application/json", json!({ "keys": keys }).to_string())
}

fn authorize(inner: &Mutex<Inner>, query: &str) -> Response {
    let q = form(query);
    let mut i = inner.lock().unwrap();
    let get = |name: &str| q.get(name).cloned().unwrap_or_default();
    if get("response_type") != "code"
        || get("client_id") != CLIENT_ID
        || get("code_challenge_method") != "S256"
        || get("code_challenge").is_empty()
        || get("state").is_empty()
        || get("nonce").is_empty()
    {
        return reply(400, "text/plain", "bad authorization request".to_owned());
    }
    i.authorizations.push(q.clone());
    i.counter += 1;
    let code = format!(
        "code-{}-{}",
        i.counter,
        URL_SAFE_NO_PAD.encode(unix_now().to_be_bytes())
    );
    i.secrets.extend([code.clone(), get("state"), get("nonce")]);
    i.codes.insert(
        code.clone(),
        Code {
            max_age: q.get("max_age").cloned(),
            nonce: get("nonce"),
            challenge: get("code_challenge"),
            redirect_uri: get("redirect_uri"),
            used: false,
        },
    );
    let mut target = form_urlencoded::Serializer::new(format!("{}?", get("redirect_uri")));
    if i.script.approve {
        target.append_pair("code", &code);
    } else {
        target.append_pair("error", "access_denied");
    }
    target.append_pair("state", &get("state"));
    match &i.script.iss_param {
        IssParam::Absent => {}
        IssParam::Issuer => {
            target.append_pair("iss", &i.base);
        }
        IssParam::Other(other) => {
            target.append_pair("iss", other);
        }
    }
    (StatusCode::FOUND, [("location", target.finish())]).into_response()
}

fn basic_ok(headers: &HeaderMap) -> bool {
    let Some(value) = headers.get("authorization").and_then(|v| v.to_str().ok()) else {
        return false;
    };
    let Some(encoded) = value.strip_prefix("Basic ") else {
        return false;
    };
    STANDARD
        .decode(encoded)
        .ok()
        .and_then(|b| String::from_utf8(b).ok())
        == Some(format!("{CLIENT_ID}:{CLIENT_SECRET}"))
}

async fn token(inner: &Mutex<Inner>, headers: &HeaderMap, body: &str) -> Response {
    let (delay, status) = {
        let i = inner.lock().unwrap();
        (i.script.token_delay, i.script.token_status)
    };
    if !delay.is_zero() {
        tokio::time::sleep(delay).await;
    }
    if let Some(status) = status {
        return reply(status, "text/plain", "scripted".to_owned());
    }
    let bad = |error: &str| {
        reply(
            400,
            "application/json",
            json!({ "error": error }).to_string(),
        )
    };
    let fields = form(body);
    let mut i = inner.lock().unwrap();
    if !basic_ok(headers) {
        return reply(
            401,
            "application/json",
            json!({"error": "invalid_client"}).to_string(),
        );
    }
    let verifier = fields.get("code_verifier").cloned().unwrap_or_default();
    i.secrets.push(verifier.clone());
    let Some(code) = fields.get("code").and_then(|c| i.codes.get(c)) else {
        return bad("invalid_grant");
    };
    let challenge = URL_SAFE_NO_PAD.encode(digest(&SHA256, verifier.as_bytes()));
    if code.used
        || fields.get("grant_type").map(String::as_str) != Some("authorization_code")
        || fields.get("redirect_uri") != Some(&code.redirect_uri)
        || challenge != code.challenge
    {
        return bad("invalid_grant");
    }
    let nonce = code.nonce.clone();
    let signed_in_again = code.max_age.is_some();
    let name = fields.get("code").cloned().unwrap_or_default();
    i.codes.get_mut(&name).unwrap().used = true;
    let now = unix_now();
    let who = i.script.who.clone();
    let mut claims = json!({
        "iss": i.base, "sub": who.sub, "aud": CLIENT_ID, "exp": now + 300, "iat": now,
        "nonce": nonce, "preferred_username": who.name,
        "email_verified": who.email_verified,
    });
    if signed_in_again {
        // What a provider does with `max_age`: it tells when the person signed in.
        claims["auth_time"] = json!(now);
    }
    if let Some(email) = &who.email {
        claims["email"] = json!(email);
    }
    if !who.groups.is_empty() {
        claims["groups"] = json!(who.groups);
    }
    if let Some(change) = i.script.claims.clone() {
        change(&mut claims);
    }
    let id_token = i.script.signing.clone().sign(&claims);
    let access = format!("at-{}", i.counter);
    i.secrets.extend([id_token.clone(), access.clone()]);
    reply(
        200,
        "application/json",
        json!({"access_token": access, "token_type": "Bearer", "expires_in": 300, "id_token": id_token})
            .to_string(),
    )
}
