//! The D-Bus connection and the calls every announcement and search makes to Avahi.

use zbus::Connection;
use zbus::proxy::MethodFlags;

pub(crate) const AVAHI: &str = "org.freedesktop.Avahi";
pub(crate) const SERVER: &str = "org.freedesktop.Avahi.Server";
/// Avahi's `Proto` and `Interface` "unspecified".
pub(crate) const ANY: i32 = -1;

/// Which bus the calls go to: the system bus, or an address (the tests' private bus).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Bus {
    /// The system bus, where `avahi-daemon` lives.
    #[default]
    System,
    /// A bus at this D-Bus address.
    Address(String),
}

pub(crate) fn why(error: &zbus::Error) -> String {
    match error {
        zbus::Error::MethodError(name, text, _) => match text {
            Some(text) => format!("{name}: {text}"),
            None => name.to_string(),
        },
        other => other.to_string(),
    }
}

pub(crate) async fn connect(bus: &Bus) -> zbus::Result<Connection> {
    match bus {
        Bus::System => Connection::system().await,
        Bus::Address(address) => {
            zbus::connection::Builder::address(address.as_str())
                .build()
                .await
        }
    }
}

pub(crate) async fn call<B, R>(proxy: &zbus::Proxy<'_>, method: &str, body: &B) -> Result<R, String>
where
    B: serde::Serialize + zbus::zvariant::DynamicType,
    R: for<'d> zbus::zvariant::DynamicDeserialize<'d>,
{
    proxy
        .call_with_flags(method, MethodFlags::NO_AUTO_START, body)
        .await
        .map_err(|e| why(&e))?
        .ok_or_else(|| format!("{method}: no reply"))
}
