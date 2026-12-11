//! The `healthcheck` subcommand (ADR rz9m decision 7): asks the server's own `/healthz` on its
//! listen address, so an exec probe works in an image without a shell or an HTTP client.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// How long the check waits for the answer.
const HEALTHCHECK_TIMEOUT: Duration = Duration::from_secs(5);
/// The most bytes of the answer that are read.
const ANSWER_MAX: u64 = 1024;

/// Whether the server listening on `listen` answers `/healthz` with 200. A wildcard listen
/// address is asked on loopback of the same family.
pub async fn healthcheck(listen: SocketAddr) -> bool {
    let ip = match listen.ip() {
        IpAddr::V4(ip) if ip.is_unspecified() => IpAddr::V4(Ipv4Addr::LOCALHOST),
        IpAddr::V6(ip) if ip.is_unspecified() => IpAddr::V6(Ipv6Addr::LOCALHOST),
        ip => ip,
    };
    let ask = async {
        let mut stream = TcpStream::connect(SocketAddr::new(ip, listen.port())).await?;
        stream
            .write_all(b"GET /healthz HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .await?;
        let mut answer = Vec::new();
        stream.take(ANSWER_MAX).read_to_end(&mut answer).await?;
        Ok::<_, std::io::Error>(answer)
    };
    matches!(
        tokio::time::timeout(HEALTHCHECK_TIMEOUT, ask).await,
        Ok(Ok(answer)) if answer.starts_with(b"HTTP/1.1 200 ")
    )
}
