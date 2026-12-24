//! The operator's Unix socket in the data directory: one JSON line in, one out, then close (ADR
//! 1zr0 note 2026-12-13 decision 5, criteria 12 and 13). It never leaves the machine.

use std::fs::{self, Permissions};
use std::io;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;

use crate::StoreError;
use crate::accounts_task::ToAccounts;
use crate::admin_wire::{ErrorWord, REQUEST_MAX, Reply, Request};
use crate::hub::ToHub;
use crate::store::io_err;

/// The socket's file name in the data directory.
pub const ADMIN_SOCKET: &str = "admin.sock";
/// The private directory the socket is bound in until its mode is set.
pub(crate) const PRIVATE_DIR: &str = "admin.sock.d";
/// The mode of that directory: its owner only.
const DIR_MODE: u32 = 0o700;
/// The mode of the socket file: its owner only.
pub(crate) const SOCKET_MODE: u32 = 0o600;
/// How long a client has to send its line.
const REQUEST_WAIT: Duration = Duration::from_secs(5);
/// The most a client that sent a bad line is let to send on, and for how long.
const DRAIN_MAX: u64 = 1024 * 1024;
const DRAIN_WAIT: Duration = Duration::from_secs(1);

/// The listening admin socket; the file is removed when it is stopped.
pub(crate) struct AdminSocket {
    path: PathBuf,
    task: JoinHandle<()>,
}

impl AdminSocket {
    /// Removes a stale socket of a process that is gone (the caller holds the directory's lock),
    /// creates the private directory `admin.sock.d` (mode `0700`), binds `admin.sock.d/admin.sock`
    /// in it, sets the socket's mode to `0600`, renames it to `admin.sock` and removes the
    /// directory, so no other user can reach the socket before its mode is set, then serves it.
    ///
    /// # Errors
    /// A failure to create the directory, bind, set the mode or rename.
    pub(crate) fn start(
        data: &Path,
        hub: mpsc::UnboundedSender<ToHub>,
        accounts: mpsc::Sender<ToAccounts>,
        stop: watch::Receiver<bool>,
    ) -> Result<Self, StoreError> {
        let path = data.join(ADMIN_SOCKET);
        let private = data.join(PRIVATE_DIR);
        match fs::remove_file(&path) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(io_err("remove", &path)(e)),
        }
        match fs::remove_dir_all(&private) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(io_err("remove", &private)(e)),
        }
        fs::DirBuilder::new()
            .mode(DIR_MODE)
            .create(&private)
            .map_err(io_err("create", &private))?;
        let temp = private.join(ADMIN_SOCKET);
        let listener = UnixListener::bind(&temp).map_err(io_err("bind", &temp))?;
        fs::set_permissions(&temp, Permissions::from_mode(SOCKET_MODE))
            .map_err(io_err("chmod", &temp))?;
        fs::rename(&temp, &path).map_err(io_err("rename", &temp))?;
        fs::remove_dir(&private).map_err(io_err("remove", &private))?;
        let owner = fs::metadata(&path).map_err(io_err("stat", &path))?.uid();
        let senders = Senders {
            hub,
            accounts,
            stop: stop.clone(),
        };
        let task = tokio::spawn(accept(listener, owner, senders, stop));
        Ok(Self { path, task })
    }

    /// Stops accepting and removes the socket file.
    pub(crate) async fn stop(self: Box<Self>) {
        self.task.abort();
        let _ = self.task.await;
        let _ = fs::remove_file(&self.path);
    }
}

/// Whether a peer may use the socket: the user that owns it, or root.
pub(crate) fn peer_allowed(peer: u32, owner: u32) -> bool {
    peer == owner || peer == 0
}

/// Where a request goes: the relay's hub or the accounts task.
#[derive(Clone)]
struct Senders {
    hub: mpsc::UnboundedSender<ToHub>,
    accounts: mpsc::Sender<ToAccounts>,
    /// Whether the server is stopping: a running backup is abandoned.
    stop: watch::Receiver<bool>,
}

async fn accept(
    listener: UnixListener,
    owner: u32,
    senders: Senders,
    mut stop: watch::Receiver<bool>,
) {
    loop {
        tokio::select! {
            _ = stop.wait_for(|stop| *stop) => return,
            accepted = listener.accept() => {
                let Ok((stream, _)) = accepted else { continue };
                let allowed = stream
                    .peer_cred()
                    .is_ok_and(|cred| peer_allowed(cred.uid(), owner));
                if allowed {
                    tokio::spawn(serve_one(stream, senders.clone()));
                }
                // Anyone else is closed without a byte.
            }
        }
    }
}

/// One request: read a line, ask the hub, write the answer (a backup's two, `admin_backup.rs`),
/// close.
async fn serve_one(stream: UnixStream, senders: Senders) {
    let (mut read, mut write) = stream.into_split();
    let request = tokio::time::timeout(REQUEST_WAIT, read_line(&mut read)).await;
    if let Ok(Some(line)) = &request
        && let Some(target) = crate::admin_backup::request(line)
    {
        crate::admin_backup::serve(target, &senders.hub, &mut write, senders.stop.clone()).await;
        let _ = write.shutdown().await;
        return;
    }
    let (reply, rude) = match request {
        Ok(Some(line)) => match Request::parse(&line) {
            Ok(request) => (ask(&senders, request).await, false),
            Err(word) => (Some(Reply::Error(word)), false),
        },
        // No complete line in time, or too long a line.
        Ok(None) | Err(_) => (Some(Reply::Error(ErrorWord::Invalid)), true),
    };
    if let Some(reply) = reply {
        let _ = write
            .write_all(format!("{}\n", reply.to_line()).as_bytes())
            .await;
    }
    let _ = write.shutdown().await;
    if rude {
        // What the client still sends is read and dropped (a little, for a little while), so
        // closing does not reset the connection before the client has read its answer.
        let mut rest = read.take(DRAIN_MAX);
        let _ = tokio::time::timeout(
            DRAIN_WAIT,
            tokio::io::copy(&mut rest, &mut tokio::io::sink()),
        )
        .await;
    }
}

/// One line of at most [`REQUEST_MAX`] bytes without its newline; `None` for a longer or
/// unfinished one or one that is not text.
async fn read_line(read: &mut tokio::net::unix::OwnedReadHalf) -> Option<String> {
    let mut reader = BufReader::new(read.take(REQUEST_MAX as u64 + 1));
    let mut line = Vec::new();
    reader.read_until(b'\n', &mut line).await.ok()?;
    if line.pop() != Some(b'\n') {
        return None;
    }
    String::from_utf8(line).ok()
}

async fn ask(senders: &Senders, request: Request) -> Option<Reply> {
    let (reply, answer) = oneshot::channel();
    if request.for_hub() {
        senders.hub.send(ToHub::Admin { request, reply }).ok()?;
    } else {
        // The operator waits for room: the admin socket never answers 503.
        senders
            .accounts
            .send(ToAccounts::Admin { request, reply })
            .await
            .ok()?;
    }
    answer.await.ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_owner_and_root_may_connect() {
        assert!(peer_allowed(1000, 1000));
        assert!(peer_allowed(0, 1000));
        assert!(!peer_allowed(1001, 1000));
        assert!(peer_allowed(0, 0));
    }
}
