//! Which rows of a running connector's file count from its next start only (`specs/0177` MM17).

use core::net::SocketAddr;

use serde::Serialize;

use crate::config::ConnectorConfig;
use crate::launch::DEFAULT_LISTEN_PORT;

/// The rows whose value in `connector.toml` is not the one the running connector started with.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NextStart {
    /// Listen port.
    pub listen_port: bool,
    /// Reachable from other devices.
    pub reachable: bool,
    /// Announce on the local network.
    pub advertise: bool,
}

impl NextStart {
    /// The rows of `config` that wait, with the connector listening on `listen` and announcing
    /// itself when `advertise`. A file without `listen` means every interface at the default port.
    #[must_use]
    pub fn of(config: &ConnectorConfig, listen: SocketAddr, advertise: bool) -> Self {
        let every = SocketAddr::from(([0, 0, 0, 0], DEFAULT_LISTEN_PORT));
        let next = config.listen_addr().unwrap_or(every);
        Self {
            listen_port: next.port() != listen.port(),
            reachable: next.ip() != listen.ip(),
            advertise: config.advertise != advertise,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::local_settings::LocalSettings;

    #[test]
    fn c59_the_three_rows_wait_each_on_its_own() {
        let mut config = LocalSettings::default().apply(None, "Shop");
        let at = |text: &str| text.parse::<SocketAddr>().unwrap();
        let of = |config: &ConnectorConfig, listen: &str| {
            let next = NextStart::of(config, at(listen), true);
            [next.listen_port, next.reachable, next.advertise]
        };
        assert_eq!(of(&config, "127.0.0.1:7447"), [false; 3]);
        assert_eq!(of(&config, "127.0.0.1:7450"), [true, false, false]);
        assert_eq!(of(&config, "0.0.0.0:7447"), [false, true, false]);
        config.advertise = false;
        assert_eq!(of(&config, "127.0.0.1:7447"), [false, false, true]);
        config.advertise = true;
        config.listen = None;
        assert_eq!(of(&config, "0.0.0.0:7447"), [false; 3]);
    }
}
