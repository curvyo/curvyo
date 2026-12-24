//! The accounts side of the admin socket over a real server and data directory (plan tasks B1.0,
//! B1.2, B1.4 and B1.5, criteria 24, 110, 111, 112): the login switch and its refusals, the
//! first-login setting, the modes and the audit log of the first write, the well-known `login`,
//! the start lines and the `accounts` and `identities` commands.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

use curvyo_account_core::{
    AccountId, Secret, Session, SessionKind, Sessions, UnixTime, encode_sessions,
};
use curvyo_sync_server::{ADMIN_SOCKET, Config, Log, Server};
use support::{Captured, http_get};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;

const PROVIDER: &str = "[[oidc]]\nid = \"keycloak\"\nname = \"Keycloak\"\nissuer = \"https://id.example.org/realms/main\"\nclient_id = \"curvyo\"\nclient_secret_file = \"SECRET\"\n";
const HTTPS: &str = "public_url = \"https://cloud.example.org\"\n";
const ADMIN: &str =
    "[[admin]]\nprovider = \"keycloak\"\nsubject = \"f81d4fae-7dec-11d0-a765-00a0c91e6bf6\"\n";

/// A data directory and a config file with `text` (`SECRET` names the secret file).
struct Cloud {
    dir: tempfile::TempDir,
}

impl Cloud {
    fn new(text: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("kc.secret"), "s3cret\n").unwrap();
        let text = text.replace("SECRET", dir.path().join("kc.secret").to_str().unwrap());
        std::fs::write(dir.path().join("cloud.toml"), text).unwrap();
        std::fs::create_dir(dir.path().join("data")).unwrap();
        Self { dir }
    }

    fn data(&self) -> std::path::PathBuf {
        self.dir.path().join("data")
    }

    fn args(&self) -> Vec<String> {
        vec![
            "--config".to_owned(),
            self.dir
                .path()
                .join("cloud.toml")
                .to_str()
                .unwrap()
                .to_owned(),
            "--listen".to_owned(),
            "127.0.0.1:0".to_owned(),
            "--data".to_owned(),
            self.data().to_str().unwrap().to_owned(),
        ]
    }

    async fn start(&self, log: &Captured) -> Server {
        let config = Config::from_args_and_env(self.args(), |_| None).unwrap();
        Server::start(&config, Log::new(log.clone())).await.unwrap()
    }

    /// The real binary's `admin` command: code, standard output, standard error.
    async fn command(&self, args: &str) -> (i32, String, String) {
        let config = self.dir.path().join("cloud.toml");
        let data = self.data();
        let args = args.to_owned();
        tokio::task::spawn_blocking(move || {
            let output = Command::new(env!("CARGO_BIN_EXE_curvyo-sync-server"))
                .arg("admin")
                .args(args.split_whitespace())
                .args(["--config", config.to_str().unwrap()])
                .args(["--data", data.to_str().unwrap()])
                .output()
                .unwrap();
            (
                output.status.code().unwrap(),
                String::from_utf8(output.stdout).unwrap(),
                String::from_utf8(output.stderr).unwrap(),
            )
        })
        .await
        .unwrap()
    }

    async fn line(&self, request: &str) -> String {
        let mut stream = UnixStream::connect(self.data().join(ADMIN_SOCKET))
            .await
            .unwrap();
        stream
            .write_all(format!("{request}\n").as_bytes())
            .await
            .unwrap();
        let mut reply = String::new();
        stream.read_to_string(&mut reply).await.unwrap();
        reply.trim_end().to_owned()
    }
}

fn mode(path: &Path) -> u32 {
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

fn started(log: &Captured) -> String {
    String::from_utf8(log.bytes()).unwrap()
}

/// Criterion 110: "configure an `OpenID` provider first"; nothing is written by the refusal.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn login_is_refused_without_a_provider_and_nothing_is_written() {
    let cloud = Cloud::new(HTTPS);
    let server = cloud.start(&Captured::default()).await;
    let reply = cloud
        .line(r#"{"command":"settings-set","key":"login","value":"optional"}"#)
        .await;
    assert_eq!(reply, r#"{"ok":false,"error":"no-provider"}"#);
    let (code, _, err) = cloud.command("settings set login optional").await;
    assert_eq!(
        (code, err.as_str()),
        (1, "Login stays off: configure an OpenID provider first.\n")
    );
    assert!(
        !cloud.data().join("accounts").exists(),
        "a refusal writes nothing"
    );
    server.shutdown().await.unwrap();
}

/// A provider but no https public URL: `no-https`, whatever the public URL is.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn login_is_refused_without_an_https_public_url() {
    for url in ["", "public_url = \"http://localhost:8787\"\n"] {
        let cloud = Cloud::new(&format!("{url}{PROVIDER}"));
        let server = cloud.start(&Captured::default()).await;
        let reply = cloud
            .line(r#"{"command":"settings-set","key":"login","value":"optional"}"#)
            .await;
        assert_eq!(reply, r#"{"ok":false,"error":"no-https"}"#, "{url}");
        let (code, _, err) = cloud.command("settings set login optional").await;
        assert_eq!(
            (code, err.as_str()),
            (1, "Login stays off: sign-in needs an https public_url.\n")
        );
        server.shutdown().await.unwrap();
    }
}

/// Other words than `off`, `optional` and `required` are invalid, and the file is never written.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn other_login_words_are_invalid() {
    let cloud = Cloud::new(&format!("{HTTPS}{PROVIDER}"));
    let server = cloud.start(&Captured::default()).await;
    for value in ["\"Required\"", "\"on\"", "true", "1"] {
        let reply = cloud
            .line(&format!(
                r#"{{"command":"settings-set","key":"login","value":{value}}}"#
            ))
            .await;
        assert_eq!(reply, r#"{"ok":false,"error":"invalid"}"#, "{value}");
    }
    assert!(!cloud.data().join("accounts").exists());
    server.shutdown().await.unwrap();
}

/// Criteria 110 and 112: with a provider and an https public URL login turns on and off, the
/// well-known document follows at once, the setting survives a restart, the start says so.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn login_turns_on_and_off_and_the_well_known_document_follows() {
    let cloud = Cloud::new(&format!("{HTTPS}{PROVIDER}{ADMIN}"));
    let log = Captured::default();
    let server = cloud.start(&log).await;
    let well_known = |addr| http_get(addr, "/.well-known/curvyo-cloud");
    let (_, body) = well_known(server.local_addr()).await;
    assert!(body.contains("\"login\":\"off\""), "{body}");
    assert!(started(&log).contains(
        "login off; OpenID provider keycloak is configured (admin settings set login optional turns sign-in on)"
    ));
    let (code, out, _) = cloud.command("settings set login optional").await;
    // The provider of this test is not reachable (b1 reads it when login is turned on): the
    // reply names it, the setting stands.
    assert_eq!(
        (code, out.as_str()),
        (
            0,
            "Login is now optional. OpenID provider keycloak cannot be reached yet; sign-in with it fails until it answers.\n"
        )
    );
    let (_, body) = well_known(server.local_addr()).await;
    assert!(body.contains("\"login\":\"optional\""), "{body}");
    let reply = cloud.line(r#"{"command":"settings"}"#).await;
    assert!(
        reply.contains(
            r#""login":"optional","grace_days":30,"grace_end":null,"create_on_first_login":false}"#
        ),
        "{reply}"
    );
    assert!(
        reply.contains(r#""effective_login":{"login":"optional","off_because":null}"#),
        "{reply}"
    );
    let reply = cloud
        .line(r#"{"command":"settings-set","key":"login","value":"optional"}"#)
        .await;
    assert!(reply.contains(r#","unreachable":["keycloak"]"#), "{reply}");
    let (_, out, _) = cloud.command("settings").await;
    assert!(out.contains("Login: optional\n"), "{out}");
    server.shutdown().await.unwrap();

    let log = Captured::default();
    let server = cloud.start(&log).await;
    assert!(
        started(&log).contains("login optional; sign-in with keycloak"),
        "{}",
        started(&log)
    );
    let (_, body) = well_known(server.local_addr()).await;
    assert!(body.contains("\"login\":\"optional\""), "{body}");
    let (code, out, _) = cloud.command("settings set login off").await;
    assert_eq!((code, out.as_str()), (0, "Login is now off.\n"));
    let (_, body) = well_known(server.local_addr()).await;
    assert!(body.contains("\"login\":\"off\""), "{body}");
    server.shutdown().await.unwrap();
}

/// A stored `optional` that the config cannot support is forced off and says why (the setting
/// stays what the admin set).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stored_login_without_a_provider_is_off_with_the_reason() {
    let cloud = Cloud::new(HTTPS);
    std::fs::create_dir(cloud.data().join("accounts")).unwrap();
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../curvyo-account-core/tests/fixtures/accounts_v1_two_accounts.json"),
        cloud.data().join("accounts/accounts.json"),
    )
    .unwrap();
    let log = Captured::default();
    let server = cloud.start(&log).await;
    assert!(started(&log).contains("login off: no OpenID provider is configured"));
    let (_, body) = http_get(server.local_addr(), "/.well-known/curvyo-cloud").await;
    assert!(body.contains("\"login\":\"off\""), "{body}");
    let (_, out, _) = cloud.command("settings").await;
    assert!(
        out.contains("Login: optional (off: no OpenID provider is configured)\n"),
        "{out}"
    );
    server.shutdown().await.unwrap();
}

/// Criterion 111: providers and no admin: the start line says nobody is admin.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_admin_named_is_printed_at_start() {
    let cloud = Cloud::new(&format!("{HTTPS}{PROVIDER}"));
    let log = Captured::default();
    let server = cloud.start(&log).await;
    assert!(started(&log).contains(
        "msg=\"no admin named: nobody is admin; name one in an [[admin]] entry and restart"
    ));
    server.shutdown().await.unwrap();
    let named = Cloud::new(&format!("{HTTPS}{PROVIDER}{ADMIN}"));
    let log = Captured::default();
    let server = named.start(&log).await;
    assert!(!started(&log).contains("no admin named"));
    server.shutdown().await.unwrap();
}

/// Criterion 112: with no provider the start says nothing new and no account file appears.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_cloud_without_a_provider_prints_nothing_new_and_writes_nothing() {
    let cloud = Cloud::new("");
    let log = Captured::default();
    let server = cloud.start(&log).await;
    let printed = started(&log);
    assert!(
        !printed.contains("login off;")
            && !printed.contains("login optional")
            && !printed.contains("OpenID"),
        "{printed}"
    );
    assert!(!cloud.data().join("accounts").exists());
    server.shutdown().await.unwrap();
}

/// Data format 3: the first write creates `accounts/` with mode 0700, `accounts.json` and
/// `audit.log` with 0600, the audit line is one settings-set line, no `sessions.json` yet.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_first_write_creates_the_files_with_their_modes_and_one_audit_line() {
    let cloud = Cloud::new("");
    let server = cloud.start(&Captured::default()).await;
    let (code, _, _) = cloud.command("settings set room_quota 5MB").await;
    assert_eq!(code, 0);
    let accounts = cloud.data().join("accounts");
    assert_eq!(mode(&accounts), 0o700);
    assert_eq!(mode(&accounts.join("accounts.json")), 0o600);
    assert_eq!(mode(&accounts.join("audit.log")), 0o600);
    assert!(!accounts.join("sessions.json").exists());
    let audit = std::fs::read_to_string(accounts.join("audit.log")).unwrap();
    let mut lines = audit.lines();
    let line = lines.next().unwrap();
    assert_eq!(lines.next(), None);
    assert!(audit.ends_with('\n'));
    // `2026-12-14T08:00:00Z event=settings-set key=room_quota by=operator`
    assert_eq!(
        line.len(),
        "2026-12-14T08:00:00Z event=settings-set key=room_quota by=operator".len()
    );
    assert!(
        line.ends_with(" event=settings-set key=room_quota by=operator"),
        "{line}"
    );
    let (_, _, _) = cloud.command("settings set create_on_first_login on").await;
    let audit = std::fs::read_to_string(accounts.join("audit.log")).unwrap();
    assert_eq!(audit.lines().count(), 2);
    assert!(
        audit
            .lines()
            .nth(1)
            .unwrap()
            .ends_with(" event=settings-set key=create_on_first_login by=operator")
    );
    server.shutdown().await.unwrap();
}

/// ADR rz9m note 2026-12-14: an `accounts/` and an `accounts.json` of slice a4 (umask modes) get
/// their modes at the first write of this version, not at the migration; a leftover temporary
/// file with a wide mode is removed and never reused.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_a4_directory_gets_its_modes_at_the_first_write() {
    let cloud = Cloud::new("");
    let accounts = cloud.data().join("accounts");
    std::fs::create_dir(&accounts).unwrap();
    std::fs::set_permissions(&accounts, std::fs::Permissions::from_mode(0o755)).unwrap();
    let file = accounts.join("accounts.json");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../curvyo-account-core/tests/fixtures/accounts_v1_settings.json"),
        &file,
    )
    .unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
    let temp = accounts.join("accounts.json.tmp");
    std::fs::write(&temp, "half").unwrap();
    std::fs::set_permissions(&temp, std::fs::Permissions::from_mode(0o666)).unwrap();
    let server = cloud.start(&Captured::default()).await;
    assert!(!temp.exists(), "a leftover is removed at the start");
    assert_eq!(
        (mode(&accounts), mode(&file)),
        (0o755, 0o644),
        "start changes no mode"
    );
    cloud.command("settings set total_quota 9MB").await;
    assert_eq!((mode(&accounts), mode(&file)), (0o700, 0o600));
    server.shutdown().await.unwrap();
}

/// Texts of the first-login setting (Proposal): a sentence each way, and the setting is listed.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn first_login_creation_is_set_and_listed() {
    let cloud = Cloud::new("");
    let server = cloud.start(&Captured::default()).await;
    let (code, out, _) = cloud.command("settings set create_on_first_login on").await;
    assert_eq!(code, 0);
    assert!(
        out.starts_with("New accounts are now created at the first sign-in."),
        "{out}"
    );
    let (_, out, _) = cloud.command("settings").await;
    assert!(
        out.ends_with("Accounts at first sign-in: created\n"),
        "{out}"
    );
    let file = std::fs::read_to_string(cloud.data().join("accounts/accounts.json")).unwrap();
    assert!(file.contains("\"create_on_first_login\": true"), "{file}");
    let (_, out, _) = cloud
        .command("settings set create_on_first_login off")
        .await;
    assert!(
        out.starts_with("New accounts are no longer created at the first sign-in."),
        "{out}"
    );
    let (code, _, err) = cloud
        .command("settings set create_on_first_login maybe")
        .await;
    assert_eq!(code, 2, "{err}");
    server.shutdown().await.unwrap();
}

/// Criteria 38 and 111: the `accounts` and `identities` commands print what the store holds and
/// nothing a provider could have sent to the terminal.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_accounts_and_identities_commands_print_the_store() {
    let cloud = Cloud::new(&format!(
        "{HTTPS}{PROVIDER}{}{ADMIN}",
        PROVIDER.replace("keycloak", "authentik")
    ));
    let (code, out, _) = cloud.command("accounts").await;
    assert_eq!(code, 1, "no server runs yet: {out}");
    let server = cloud.start(&Captured::default()).await;
    let (_, out, _) = cloud.command("accounts").await;
    assert_eq!(out, "No accounts yet.\n");
    let (_, out, _) = cloud.command("identities").await;
    assert_eq!(
        out,
        "Login is off: nobody signs in, so no sign-in is refused.\n"
    );
    cloud.command("settings set login optional").await;
    let (_, out, _) = cloud.command("identities").await;
    assert!(
        out.starts_with("No refused sign-ins since the server started at "),
        "{out}"
    );
    let reply = cloud.line(r#"{"command":"identities"}"#).await;
    assert!(
        reply.starts_with(r#"{"ok":true,"login":"optional","started":"#),
        "{reply}"
    );
    assert!(reply.ends_with(r#""identities":[]}"#), "{reply}");
    server.shutdown().await.unwrap();

    // Two stored accounts (the golden file) and a session of the second one signed in before the
    // start: the subject entry names the first as admin, a session from before the start gives
    // no admin right.
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../curvyo-account-core/tests/fixtures/accounts_v1_two_accounts.json"),
        cloud.data().join("accounts/accounts.json"),
    )
    .unwrap();
    let mut sessions = Sessions::default();
    let now = UnixTime(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs(),
    );
    let ben = AccountId::parse("ffeeddccbbaa99887766554433221100").unwrap();
    let before_start = UnixTime(now.0 - 60);
    sessions.insert(
        Session::new(
            Secret([7; 32]).hash(),
            ben,
            SessionKind::Browser,
            before_start,
            true,
        ),
        now,
    );
    let mut ended = Session::new(
        Secret([8; 32]).hash(),
        ben,
        SessionKind::Browser,
        UnixTime(now.0 - 40 * 86_400),
        false,
    );
    ended.last_use = UnixTime(now.0 - 40 * 86_400);
    sessions.restore(ended);
    std::fs::write(
        cloud.data().join("accounts/sessions.json"),
        encode_sessions(&sessions),
    )
    .unwrap();
    let server = cloud.start(&Captured::default()).await;
    let (_, out, _) = cloud.command("accounts").await;
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 3, "{out}");
    assert!(lines[0].starts_with("ACCOUNT "), "{out}");
    let marc = lines.iter().find(|l| l.contains(" marc ")).unwrap();
    let ben_line = lines.iter().find(|l| l.contains(" ben ")).unwrap();
    assert!(
        marc.starts_with("00112233445566778899aabbccddeeff  keycloak  "),
        "{marc}"
    );
    assert!(marc.contains("  2026-12-14  2026-12-14    yes  "), "{marc}");
    assert!(
        marc.ends_with("         0  -             0  0 B   none"),
        "{marc}"
    );
    assert!(
        ben_line.contains("  -      "),
        "no admin right from before the start: {ben_line}"
    );
    assert!(
        ben_line.ends_with("         1  -             0  0 B   none"),
        "the ended session is gone: {ben_line}"
    );
    let sessions = std::fs::read_to_string(cloud.data().join("accounts/sessions.json")).unwrap();
    assert!(
        !sessions.contains(&Secret([8; 32]).hash().to_string()),
        "ended sessions are dropped at load"
    );
    assert!(sessions.contains(&Secret([7; 32]).hash().to_string()));
    server.shutdown().await.unwrap();
}
