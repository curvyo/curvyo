//! One machine's input hook as a process (ADR 2sak decision 3): started once the connector
//! listens, with a fresh token on stdin, restarted after an exit with a growing wait, stopped
//! (the whole process group killed and reaped) when the configuration drops them or the
//! connector ends.

use std::io::Write;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::process::{Child, ChildStdin, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use curvyo_connector_core::{InputConfig, Restarts, input_environment};

use super::{HookFolders, command, kill_group};
use crate::hub::Hub;
use crate::spki::SpkiHash;

/// How often the supervisor looks at the hook and the configuration.
const NAP: Duration = Duration::from_millis(50);

/// Where the connector listens and which key it presents: what a hook needs to connect.
#[derive(Debug, Clone, Copy)]
pub struct Endpoint {
    /// The listening address.
    pub addr: SocketAddr,
    /// The SPKI hash of the connector's key.
    pub pin: SpkiHash,
}

impl Endpoint {
    /// The address a hook on this host connects to: a wildcard listen address means loopback.
    #[must_use]
    pub fn connect_to(&self) -> SocketAddr {
        let ip = match self.addr.ip() {
            IpAddr::V4(v4) if v4.is_unspecified() => IpAddr::V4(Ipv4Addr::LOCALHOST),
            IpAddr::V6(v6) if v6.is_unspecified() => IpAddr::V6(Ipv6Addr::LOCALHOST),
            other => other,
        };
        SocketAddr::new(ip, self.addr.port())
    }
}

/// A running input hook.
struct Running {
    input: InputConfig,
    child: Child,
    /// Open until the hook is to end: its end tells the hook the connector is gone.
    stdin: Option<ChildStdin>,
}

impl Running {
    fn stop(mut self) {
        drop(self.stdin.take());
        kill_group(&mut self.child);
    }
}

/// Starts `input`: a new token, the hook's environment, the token as the first line of stdin.
fn start(
    hub: &Hub,
    folders: &HookFolders,
    endpoint: &Endpoint,
    input: &InputConfig,
) -> Option<Running> {
    let path = folders.resolve(&input.hook).ok()?;
    let token = hub.mint_input_token(input)?;
    let env = input_environment(
        input,
        &endpoint.connect_to().to_string(),
        &endpoint.pin.to_hex(),
        hub.machine_id(),
    );
    let mut command = command(&path, &env);
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit());
    let mut child = command.spawn().ok()?;
    let mut stdin = child.stdin.take();
    let wrote = stdin
        .as_mut()
        .is_some_and(|pipe| writeln!(pipe, "{token}").is_ok() && pipe.flush().is_ok());
    if !wrote {
        kill_group(&mut child);
        return None;
    }
    Some(Running {
        input: input.clone(),
        child,
        stdin,
    })
}

/// One look: the hook is stopped when it is no longer configured, reaped when it ended, started
/// when it is configured, not running and its wait is over.
fn step(
    (hub, folders, endpoint): (&Hub, &HookFolders, &Endpoint),
    running: &mut Option<Running>,
    restarts: &mut Restarts,
    now: Duration,
) {
    let wanted = hub.input_config();
    if let Some(hook) = running.as_mut() {
        if wanted.as_ref() != Some(&hook.input) {
            if let Some(hook) = running.take() {
                hook.stop();
            }
            *restarts = Restarts::default();
        } else if hook.child.try_wait().is_ok_and(|ended| ended.is_some()) {
            if let Some(hook) = running.take() {
                hook.stop();
            }
            restarts.ended(now);
        }
        return;
    }
    let Some(input) = wanted else { return };
    if !restarts.may_start(now) {
        return;
    }
    *running = start(hub, folders, endpoint, &input);
    if running.is_some() {
        restarts.started(now);
    } else {
        restarts.ended(now);
    }
}

/// The supervisor thread: it ends, and takes the hook with it, when `shutdown` is set.
pub fn spawn(
    hub: Arc<Hub>,
    folders: HookFolders,
    endpoint: Endpoint,
    shutdown: Arc<AtomicBool>,
) -> JoinHandle<()> {
    thread::spawn(move || {
        let began = Instant::now();
        let mut running: Option<Running> = None;
        let mut restarts = Restarts::default();
        while !shutdown.load(Ordering::Relaxed) {
            step(
                (&hub, &folders, &endpoint),
                &mut running,
                &mut restarts,
                began.elapsed(),
            );
            thread::sleep(NAP);
        }
        if let Some(hook) = running.take() {
            hook.stop();
        }
    })
}
