//! `curvyo-sync-server admin backup <empty directory>` (criterion 101, UX notes 23.2) on both
//! ends of the admin socket: the request line, the two answer lines and the operator's texts.
//!
//! Unlike every other request, a backup is answered with two lines: `started` once the hub took
//! the cut, `written` (or the failure) once the copy is synced and marked.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use tokio::io::AsyncWriteExt;
use tokio::net::unix::OwnedWriteHalf;
use tokio::sync::{mpsc, oneshot, watch};

use crate::admin_socket::ADMIN_SOCKET;
use crate::admin_text::{approximate, utc_minute};
use crate::admin_wire::ErrorWord;
use crate::data_backup::{self, BackupError};
use crate::hub::ToHub;

/// The request line's command word.
const COMMAND: &str = "backup";

/// The target of a backup request line, `None` for a line of another command; a backup line
/// whose directory is missing, relative or beside another key is `Some(Err(Invalid))`.
pub(crate) fn request(line: &str) -> Option<Result<PathBuf, ErrorWord>> {
    let value: Value = serde_json::from_str(line).ok()?;
    let object = value.as_object()?;
    if object.get("command").and_then(Value::as_str) != Some(COMMAND) {
        return None;
    }
    let directory = object
        .get("directory")
        .and_then(Value::as_str)
        .filter(|_| object.len() == 2)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute());
    Some(directory.ok_or(ErrorWord::Invalid))
}

/// The failure line of `error`.
fn failure(error: &BackupError) -> Value {
    match error {
        BackupError::NotEmpty => json!({"ok": false, "error": "not-empty"}),
        BackupError::InsideData => json!({"ok": false, "error": "inside-data"}),
        BackupError::Write(cause) => json!({"ok": false, "error": "write", "cause": cause}),
    }
}

/// Serves one backup request on the socket: the hub's cut, the `started` line, the copy off the
/// async threads (abandoned when the server stops), the last line.
pub(crate) async fn serve(
    target: Result<PathBuf, ErrorWord>,
    hub: &mpsc::UnboundedSender<ToHub>,
    write: &mut OwnedWriteHalf,
    stop: watch::Receiver<bool>,
) {
    let send = async |write: &mut OwnedWriteHalf, line: Value| {
        let _ = write.write_all(format!("{line}\n").as_bytes()).await;
    };
    let target = match target {
        Ok(target) => target,
        Err(word) => return send(write, json!({"ok": false, "error": word.word()})).await,
    };
    let (reply, answer) = oneshot::channel();
    let asked = ToHub::BackupCut {
        target: target.clone(),
        reply,
    };
    if hub.send(asked).is_err() {
        return;
    }
    let cut = match answer.await {
        Ok(Ok(cut)) => cut,
        Ok(Err(error)) => return send(write, failure(&error)).await,
        Err(_) => return,
    };
    let started = json!({"ok": true, "backup": "started", "rooms": cut.rooms, "bytes": cut.bytes});
    send(write, started).await;
    let copied = tokio::task::spawn_blocking(move || {
        let result = data_backup::write(&cut, &target, &|| *stop.borrow());
        (result, cut.rooms, cut.bytes, cut.at)
    })
    .await;
    let line = match copied {
        Ok((Ok(()), rooms, bytes, at)) => {
            json!({"ok": true, "backup": "written", "rooms": rooms, "bytes": bytes, "at": at})
        }
        Ok((Err(error), ..)) => failure(&error),
        Err(_) => failure(&BackupError::Write("the copy stopped".to_owned())),
    };
    send(write, line).await;
}

/// "20 rooms" or "1 room".
fn rooms_text(rooms: u64) -> String {
    if rooms == 1 {
        "1 room".to_owned()
    } else {
        format!("{rooms} rooms")
    }
}

/// The operator's command over the socket of `data`: prints UX notes 23.2's lines; the exit code
/// (0 written, 1 refused, failed or no server).
pub(crate) fn run(data: &Path, target: &Path, out: &mut impl Write, err: &mut impl Write) -> i32 {
    let target = std::env::current_dir().map_or_else(|_| target.to_owned(), |d| d.join(target));
    let shown = target.display().to_string();
    let Ok(mut stream) = UnixStream::connect(data.join(ADMIN_SOCKET)) else {
        let _ = writeln!(err, "No Curvyo cloud is running on {}.", data.display());
        return 1;
    };
    let request = json!({"command": COMMAND, "directory": shown});
    if writeln!(stream, "{request}").is_err() {
        return broken(err);
    }
    let mut lines = BufReader::new(stream).lines();
    loop {
        let Some(Ok(line)) = lines.next() else {
            return broken(err);
        };
        let Ok(value) = serde_json::from_str::<Value>(&line) else {
            return broken(err);
        };
        let number = |key: &str| value.get(key).and_then(Value::as_u64).unwrap_or(0);
        match (
            value.get("backup").and_then(Value::as_str),
            value.get("error").and_then(Value::as_str),
        ) {
            (Some("started"), _) => {
                let _ = writeln!(
                    out,
                    "Backing up {} ({}) to {shown} while serving",
                    rooms_text(number("rooms")),
                    approximate(number("bytes"))
                );
            }
            (Some("written"), _) => {
                let at = number("at");
                let _ = writeln!(
                    out,
                    "Backup written: {}, {}, consistent at {}:{:02} UTC",
                    rooms_text(number("rooms")),
                    approximate(number("bytes")),
                    utc_minute(at),
                    at % 60
                );
                return 0;
            }
            (_, Some(word)) => {
                let cause = value.get("cause").and_then(Value::as_str).unwrap_or(word);
                let _ = writeln!(err, "{}", refusal(word, &shown, cause));
                return 1;
            }
            _ => return broken(err),
        }
    }
}

/// The text of a refusal or failure.
fn refusal(word: &str, shown: &str, cause: &str) -> String {
    match word {
        "not-empty" => format!("{shown} is not empty. Choose an empty directory."),
        // Proposal: UX notes 23.2 names no text for this refusal.
        "inside-data" => {
            format!("{shown} is inside the data directory. Choose a directory outside it.")
        }
        _ => format!("Could not write {shown}: {cause}. The data directory is unchanged."),
    }
}

fn broken(err: &mut impl Write) -> i32 {
    let _ = writeln!(
        err,
        "The server did not answer as expected. Nothing was changed that it did not report."
    );
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_request_line_names_an_absolute_directory() {
        assert_eq!(request("{\"command\":\"rooms\"}"), None);
        assert_eq!(
            request("{\"command\":\"backup\",\"directory\":\"/srv/b\"}"),
            Some(Ok(PathBuf::from("/srv/b")))
        );
        for bad in [
            "{\"command\":\"backup\"}",
            "{\"command\":\"backup\",\"directory\":\"rel\"}",
            "{\"command\":\"backup\",\"directory\":\"/b\",\"x\":1}",
        ] {
            assert_eq!(request(bad), Some(Err(ErrorWord::Invalid)), "{bad}");
        }
    }

    #[test]
    fn the_texts_are_ux_notes_23_2() {
        assert_eq!(rooms_text(1), "1 room");
        assert_eq!(rooms_text(20), "20 rooms");
        assert_eq!(
            refusal("not-empty", "/backup/2026-12-23", ""),
            "/backup/2026-12-23 is not empty. Choose an empty directory."
        );
        assert_eq!(
            refusal(
                "write",
                "/backup/2026-12-23",
                "No space left on device (os error 28)"
            ),
            "Could not write /backup/2026-12-23: No space left on device (os error 28). The data \
             directory is unchanged."
        );
    }
}
