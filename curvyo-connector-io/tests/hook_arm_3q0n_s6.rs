//! `specs/3q0n` slice 6 (ADR 2sak) at the connector: the input hook's client is minted when
//! `[[inputs]]` names it, its token reaches the hook program on stdin, the connector reads its
//! kind from the client record, the arm is taken only from `curvyoctl` on the host, and every
//! rule of the app holds for it. A wrapper script stands in for the hook program (it records
//! what the connector gave it); the real program runs in `curvyo-connector-server`'s tests.
//! Waiting is by message or by a deadline, never by a fixed sleep.
#![cfg(target_os = "linux")] // the rig finds its programs in /proc
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, Instant};

use common::WAIT;
use common::service::{CTL, Service, fake_config, service_config};
use curvyo_connector_core::{
    ClientKind, ErrorCode, InputConfig, JogAxis, JogDirection, JogStep, Message,
};
use curvyo_connector_io::client::{CONNECT_TIMEOUT, Connection, open_paired_as};
use curvyo_connector_io::hooks::HookFolders;
use curvyo_connector_io::server::RunningServer;
use curvyo_connector_io::token::Token;

fn poll(what: &str, mut done: impl FnMut() -> bool) {
    let until = Instant::now() + WAIT;
    while Instant::now() < until {
        if done() {
            return;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("timed out: {what}");
}

/// Whether a process whose command line contains `needle` runs.
fn runs(needle: &str) -> bool {
    std::fs::read_dir("/proc")
        .unwrap()
        .flatten()
        .filter_map(|e| std::fs::read(e.path().join("cmdline")).ok())
        .any(|cmd| String::from_utf8_lossy(&cmd).contains(needle))
}

struct Rig {
    svc: Service,
    out: tempfile::TempDir,
    hooks: tempfile::TempDir,
    owner: Token,
    hook: Token,
}

fn input() -> InputConfig {
    InputConfig {
        id: "dial".into(),
        hook: "jog-input".into(),
        args: vec![2],
    }
}

/// A connector configured with one input hook whose program is a wrapper that records its
/// environment and the first line of its stdin, then waits for the end of stdin.
fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let hooks = tempfile::tempdir().unwrap();
    let script = hooks.path().join("jog-input");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\nread token\nenv | sort > {0}/env\nprintf '%s\\n' \"$token\" > {0}/token.tmp\nmv {0}/token.tmp {0}/token\ncat > /dev/null\n",
            out.path().display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let folders = HookFolders::only(hooks.path(), dir.path()).unwrap();
    let mut config = service_config(dir.path(), Duration::from_mins(30));
    config.hooks = Some((folders, Duration::from_secs(5)));
    let server = RunningServer::start_service(&config).unwrap();
    let notices = server.take_notices().unwrap();
    let svc = Service {
        server,
        dir,
        notices,
    };
    let mut first = svc.insecure();
    let mut wanted = fake_config(20);
    wanted.machines[0].inputs = vec![input()];
    let wanted = wanted;
    let Message::ConfigApplied {
        token: Some(token), ..
    } = svc.apply(&mut first, wanted)
    else {
        panic!("not applied");
    };
    let owner = Token::from_hex(token.expose()).unwrap();
    let token_file = out.path().join("token");
    poll("the hook program got its token", || token_file.exists());
    let hook = Token::from_hex(std::fs::read_to_string(&token_file).unwrap().trim()).unwrap();
    Rig {
        svc,
        out,
        hooks,
        owner,
        hook,
    }
}

impl Rig {
    fn open(&self, kind: ClientKind, token: &Token) -> Connection {
        open_paired_as(
            kind,
            &self.svc.address(),
            self.svc.server.spki(),
            token,
            CONNECT_TIMEOUT,
        )
        .unwrap()
        .0
    }
}

fn ask(c: &mut Connection, message: &Message) -> Message {
    c.request(message, Instant::now() + WAIT).unwrap()
}

fn code(answer: &Message) -> Option<ErrorCode> {
    match answer {
        Message::Error { code, .. } => Some(*code),
        _ => None,
    }
}

fn jog() -> Message {
    Message::Jog {
        axis: JogAxis::X,
        direction: JogDirection::Plus,
        step: JogStep::One,
        hold: false,
    }
}

fn armed_of(answer: &Message) -> bool {
    matches!(answer, Message::JogArm { armed: true, .. })
}

/// Reads pushed messages until a status carries `armed`.
fn until_armed(c: &mut Connection, armed: bool) {
    let until = Instant::now() + WAIT;
    while Instant::now() < until {
        if let Message::Status { hook_armed, .. } = c.recv_message(until).unwrap()
            && hook_armed == armed
        {
            return;
        }
    }
    panic!("no status with hook_armed = {armed}");
}

/// Reads pushed messages until the status says the head is jogging.
fn wait_jogging(c: &mut Connection) {
    let until = Instant::now() + WAIT;
    while Instant::now() < until {
        if let Message::Status { state, .. } = c.recv_message(until).unwrap()
            && state == curvyo_connector_core::State::Jogging
        {
            return;
        }
    }
    panic!("the head never jogged");
}

fn admin(rig: &Rig) -> String {
    rig.svc.file("admin.log")
}

/// S6-C1: `[[inputs]]` mints the client `hook-dial` as an owner and logs it; the program gets the
/// token on stdin (not in its environment) and the address, key and arguments in the
/// environment; a second input and a hook that is not installed are refused.
#[test]
fn s6_c01_the_input_hook_gets_a_client_a_token_on_stdin_and_a_fixed_environment() {
    let rig = rig();
    let env = std::fs::read_to_string(rig.out.path().join("env")).unwrap();
    let have = |line: &str| env.lines().any(|l| l == line);
    assert!(
        have("CURVYO_HOOK_KIND=input") && have("CURVYO_INPUT=dial"),
        "{env}"
    );
    assert!(
        have("CURVYO_ARGS=2") && have("CURVYO_HOOK_PROTOCOL=1"),
        "{env}"
    );
    assert!(
        have(&format!("CURVYO_CONNECTOR={}", rig.svc.address())),
        "{env}"
    );
    let pin = rig.svc.server.spki().to_hex();
    assert!(have(&format!("CURVYO_CONNECTOR_PIN={pin}")), "{env}");
    let token = std::fs::read_to_string(rig.out.path().join("token")).unwrap();
    assert!(
        !env.contains(token.trim()),
        "the token is never in the environment"
    );
    let mut owner = rig.open(ClientKind::Ctl, &rig.owner);
    let Message::Clients { clients } = ask(&mut owner, &Message::ListClients) else {
        panic!("no clients");
    };
    assert!(clients.iter().any(|c| c.name == "hook-dial"), "{clients:?}");
    let log = admin(&rig);
    assert!(log.contains("input-hook-added"), "{log}");
    let Message::Config { mut config } = ask(&mut owner, &Message::GetConfig) else {
        panic!("no config");
    };
    assert_eq!(config.format, 12);
    config.machines[0].inputs.push(InputConfig {
        id: "two".into(),
        ..input()
    });
    let refused = ask(
        &mut owner,
        &Message::ApplyConfig {
            config: config.clone(),
            client_name: CTL.into(),
        },
    );
    assert_eq!(code(&refused), Some(ErrorCode::InvalidConfig));
    config.machines[0].inputs = vec![InputConfig {
        hook: "not-installed".into(),
        ..input()
    }];
    let refused = ask(
        &mut owner,
        &Message::ApplyConfig {
            config,
            client_name: CTL.into(),
        },
    );
    assert_eq!(code(&refused), Some(ErrorCode::InvalidConfig));
}

/// S6-C2, S6-C3, S6-C7, S6-C8: an unarmed hook moves nothing; only `curvyoctl` on the host arms,
/// whatever the hook greets with; every owner may disarm and ask; the status says "armed" to every
/// client; an owner's hook jogs under the app's rules; a member's hook is refused.
#[test]
fn s6_c02_c03_c07_c08_arm_rules_and_the_member_hook() {
    let rig = rig();
    let mut hook = rig.open(ClientKind::Hook, &rig.hook);
    let mut app = rig.open(ClientKind::App, &rig.owner);
    let mut ctl = rig.open(ClientKind::Ctl, &rig.owner);
    // S6-C3: not armed, nothing moves.
    assert_eq!(code(&ask(&mut hook, &jog())), Some(ErrorCode::NotArmed));
    assert_eq!(
        code(&ask(&mut hook, &Message::JogKeep)),
        Some(ErrorCode::NotArmed)
    );
    // S6-C7: arming from the app, the hook, or the hook's token greeting as curvyoctl is refused.
    let mut disguised = rig.open(ClientKind::Ctl, &rig.hook);
    for c in [&mut app, &mut hook, &mut disguised] {
        assert_eq!(
            code(&ask(c, &Message::ArmJog)),
            Some(ErrorCode::ArmLocalOnly)
        );
    }
    assert!(!armed_of(&ask(&mut app, &Message::GetJogArm)));
    let armed = ask(&mut ctl, &Message::ArmJog);
    let Message::JogArm {
        armed: true,
        remaining_s: Some(left),
        by,
    } = armed
    else {
        panic!("{armed:?}");
    };
    assert!((590..=600).contains(&left), "{left}");
    assert_eq!(by.as_deref(), Some(CTL));
    // S6-C8: every client's status says so.
    until_armed(&mut app, true);
    until_armed(&mut hook, true);
    // S6-C2: an armed owner's hook jogs like the app.
    hook.send(&jog()).unwrap();
    wait_jogging(&mut hook);
    // Any owner may disarm and ask; each call is a log line.
    assert!(!armed_of(&ask(&mut app, &Message::DisarmJog)));
    assert_eq!(code(&ask(&mut hook, &jog())), Some(ErrorCode::NotArmed));
    let log = admin(&rig);
    for event in ["jog-armed", "jog-disarmed", "jog-arm-status"] {
        assert!(log.contains(event), "{event} in {log}");
    }
    // S6-C2: a member's hook gets OwnerRequired for every jog and every arm call.
    let clients = rig.svc.dir.path().join("clients.json");
    let text = std::fs::read_to_string(&clients).unwrap();
    let (before, after) = text.split_once("\"hook-dial\"").unwrap();
    let after = after.replacen("\"owner\"", "\"member\"", 1);
    std::fs::write(&clients, format!("{before}\"hook-dial\"{after}")).unwrap();
    let mut member = rig.open(ClientKind::Hook, &rig.hook);
    for message in [
        jog(),
        Message::JogKeep,
        Message::ArmJog,
        Message::DisarmJog,
        Message::GetJogArm,
    ] {
        let answer = ask(&mut member, &message);
        assert_eq!(code(&answer), Some(ErrorCode::OwnerRequired), "{message:?}");
    }
    // `JogStop` is always taken: it has no answer to wait for, and the connection stays open.
    member.send(&Message::JogStop).unwrap();
}

/// S6-C1: removing the input from the configuration revokes its client at once and ends the
/// program with everything it started; ending the connector leaves no process behind.
#[test]
fn s6_c01_removing_the_input_revokes_its_client_and_stops_the_program() {
    let rig = rig();
    let marker = rig.hooks.path().display().to_string();
    assert!(runs(&marker), "the hook program runs");
    let mut owner = rig.open(ClientKind::Ctl, &rig.owner);
    let Message::Config { mut config } = ask(&mut owner, &Message::GetConfig) else {
        panic!("no config");
    };
    config.machines[0].inputs.clear();
    let applied = ask(
        &mut owner,
        &Message::ApplyConfig {
            config,
            client_name: CTL.into(),
        },
    );
    assert!(
        matches!(applied, Message::ConfigApplied { .. }),
        "{applied:?}"
    );
    let refused = open_paired_as(
        ClientKind::Hook,
        &rig.svc.address(),
        rig.svc.server.spki(),
        &rig.hook,
        CONNECT_TIMEOUT,
    );
    assert!(refused.is_err(), "the revoked token no longer logs in");
    poll("the program ended", || !runs(&marker));
    let Rig { svc, hooks, .. } = rig;
    drop(owner);
    drop(svc);
    let _ = hooks;
}

/// The program is gone with the connector.
#[test]
fn s6_c01_ending_the_connector_ends_the_program() {
    let rig = rig();
    let marker = rig.hooks.path().display().to_string();
    assert!(runs(&marker));
    let Rig {
        svc, hooks, out, ..
    } = rig;
    drop(svc);
    poll("the program ended with the connector", || !runs(&marker));
    let _ = (hooks, out);
}
