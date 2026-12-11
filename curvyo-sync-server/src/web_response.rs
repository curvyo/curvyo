//! The HTTP answer for a web app path (ADR 1zr0 decision 3): the file streamed from disk per
//! request, the one static notice, or "not found".

use std::io;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll, ready};

use axum::body::{Body, Bytes, HttpBody};
use axum::http::header::{CACHE_CONTROL, CONTENT_LENGTH, CONTENT_TYPE};
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use http_body::{Frame, SizeHint};
use tokio::io::{AsyncRead, ReadBuf};

use crate::web::{CACHE_OTHER, Resolved, WebApp, WebFile};

/// The bytes read from a file per body chunk.
const CHUNK: usize = 64 * 1024;

/// The answer for `path`: resolved off the async threads, then streamed.
pub(crate) async fn answer(web: Arc<WebApp>, path: String, version: &'static str) -> Response {
    let resolved = tokio::task::spawn_blocking(move || web.resolve(&path))
        .await
        .unwrap_or(Resolved::NotFound);
    match resolved {
        Resolved::File(file) => match stream(&file).await {
            Ok(response) => response,
            Err(_) => not_found(),
        },
        Resolved::Notice => notice(version),
        Resolved::NotFound => not_found(),
    }
}

async fn stream(file: &WebFile) -> io::Result<Response> {
    let handle = tokio::fs::File::open(&file.path).await?;
    let len = handle.metadata().await?.len();
    let body = FileBody {
        file: handle,
        left: len,
        buf: vec![0; CHUNK].into_boxed_slice(),
    };
    let mut response = Body::new(body).into_response();
    let headers = response.headers_mut();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static(file.content_type));
    headers.insert(CACHE_CONTROL, HeaderValue::from_static(file.cache_control));
    headers.insert(CONTENT_LENGTH, HeaderValue::from(len));
    Ok(response)
}

/// The page shown while the web app is missing or of another version (UX notes 5.4): plain
/// HTML in the browser's own light or dark colours, no script, no path, no version list.
pub(crate) fn notice_page(version: &str) -> String {
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"color-scheme\" content=\"light dark\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <title>Curvyo cloud</title>\n</head>\n<body>\n<h1>Curvyo cloud</h1>\n\
         <p>No web app of version {version} is installed on this server. Devices keep syncing. \
         The operator installs it as the guide describes.</p>\n</body>\n</html>\n"
    )
}

fn notice(version: &str) -> Response {
    (
        StatusCode::SERVICE_UNAVAILABLE,
        [
            (CONTENT_TYPE, "text/html; charset=utf-8"),
            (CACHE_CONTROL, CACHE_OTHER),
        ],
        notice_page(version),
    )
        .into_response()
}

fn not_found() -> Response {
    (
        StatusCode::NOT_FOUND,
        [(CONTENT_TYPE, "text/plain; charset=utf-8")],
        "not found\n",
    )
        .into_response()
}

/// A file's bytes in chunks as they are read, so a large file never sits in memory whole.
struct FileBody {
    file: tokio::fs::File,
    left: u64,
    buf: Box<[u8]>,
}

impl HttpBody for FileBody {
    type Data = Bytes;
    type Error = io::Error;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, io::Error>>> {
        let this = self.get_mut();
        if this.left == 0 {
            return Poll::Ready(None);
        }
        let mut read = ReadBuf::new(&mut this.buf);
        ready!(Pin::new(&mut this.file).poll_read(cx, &mut read))?;
        let filled = read.filled();
        if filled.is_empty() {
            // The file shrank while it was served: the length already sent cannot be met.
            return Poll::Ready(Some(Err(io::ErrorKind::UnexpectedEof.into())));
        }
        let take = filled
            .len()
            .min(usize::try_from(this.left).unwrap_or(usize::MAX));
        this.left -= u64::try_from(take).unwrap_or(this.left);
        Poll::Ready(Some(Ok(Frame::data(Bytes::copy_from_slice(
            &filled[..take],
        )))))
    }

    fn is_end_stream(&self) -> bool {
        self.left == 0
    }

    fn size_hint(&self) -> SizeHint {
        SizeHint::with_exact(self.left)
    }
}
