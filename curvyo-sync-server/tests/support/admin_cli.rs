//! The operator's side of a test cloud: one JSON line on the admin socket, and the `admin`
//! command line with its texts and exit code.

#![allow(dead_code)]

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;

use serde_json::Value;

/// One request line on the admin socket of `data`; the reply line.
pub async fn line(data: &Path, request: &str) -> String {
    let socket = data.join(curvyo_sync_server::ADMIN_SOCKET);
    let request = request.to_owned();
    tokio::task::spawn_blocking(move || {
        let mut stream = UnixStream::connect(socket).unwrap();
        writeln!(stream, "{request}").unwrap();
        let mut reply = String::new();
        BufReader::new(stream).read_line(&mut reply).unwrap();
        reply.trim_end().to_owned()
    })
    .await
    .unwrap()
}

/// As [`line`], parsed.
pub async fn json(data: &Path, request: &str) -> Value {
    let reply = line(data, request).await;
    serde_json::from_str(&reply).unwrap_or_else(|e| panic!("{e}: {reply}"))
}

/// `curvyo-sync-server admin <args> --data <data>`: the exit code, standard output and standard
/// error.
pub async fn command(data: &Path, args: &str) -> (i32, String, String) {
    let mut words: Vec<String> = args.split_whitespace().map(str::to_owned).collect();
    words.extend(["--data".to_owned(), data.display().to_string()]);
    tokio::task::spawn_blocking(move || {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = curvyo_sync_server::admin(&words, |_| None, &mut out, &mut err);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    })
    .await
    .unwrap()
}
