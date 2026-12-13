//! The cloud's announcement on the local network (ADR 49wc decision 10, criteria 5 and 130): what
//! is announced and when, and the advertiser that holds it while the server runs.
//!
//! A cloud announces itself only with a `public_url` and `discovery` on, and then announces the
//! public URL's port, never the server's own. The records are `curvyo_sync_core::discovery`'s: name,
//! protocol and URL, nothing about the machine, a user or a document.

use curvyo_sync_core::discovery as cloud;

use crate::config::Config;
use crate::log::Log;
use crate::well_known::cloud_name;

/// What a cloud announces, or why it announces nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Plan {
    /// Setting `discovery` is off.
    Off,
    /// No `public_url`: the cloud is not announced and its plain port never is (criterion 130).
    NoPublicUrl,
    /// The public URL is this computer's (`http://localhost`): no other computer can use it.
    ThisComputer,
    /// The public URL does not fit one DNS-SD TXT string.
    UrlTooLong,
    /// Announce this service.
    Announce {
        /// The instance label and the TXT `name`'s source.
        name: String,
        /// The public URL's port.
        port: u16,
        /// The public URL.
        url: String,
    },
}

/// What `config` announces.
pub(crate) fn plan(config: &Config) -> Plan {
    if !config.discovery {
        return Plan::Off;
    }
    let Some(url) = &config.public_url else {
        return Plan::NoPublicUrl;
    };
    if url.is_loopback() {
        return Plan::ThisComputer;
    }
    let name = cloud_name(config.name.as_deref(), Some(url));
    // The URL is checked here once, so the advertiser never meets a record that does not fit.
    if cloud::txt_strings(
        &name,
        curvyo_sync_core::PROTOCOL_VERSION.into(),
        &url.to_string(),
    )
    .is_err()
    {
        return Plan::UrlTooLong;
    }
    Plan::Announce {
        name,
        port: url.port(),
        url: url.to_string(),
    }
}

impl Plan {
    /// The start line about discovery, `None` where the public-URL line already says it all.
    pub(crate) fn start_line(&self) -> Option<String> {
        match self {
            Self::NoPublicUrl => None,
            Self::Off => {
                Some("discovery off: this cloud is not announced on the network".to_owned())
            }
            Self::ThisComputer => Some(
                "public URL is this computer only: nothing is announced on the network".to_owned(),
            ),
            Self::UrlTooLong => Some(
                "discovery: the public URL is too long for a DNS-SD record, nothing is announced"
                    .to_owned(),
            ),
            Self::Announce { name, port, url } => Some(format!(
                "discovery: announcing {} as \"{}\" at {url} (port {port}), with txtvers, proto, \
                 name and url",
                cloud::SERVICE_TYPE,
                cloud::cut(name, cloud::MAX_LABEL_BYTES),
            )),
        }
    }
}

/// Which D-Bus the announcement goes to: the system bus, or another one in the tests.
#[cfg(target_os = "linux")]
pub use curvyo_dnssd_io::Bus;

/// There is no Avahi off Linux; the type exists so that `Server::start_on` has one signature.
#[cfg(not(target_os = "linux"))]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Bus {
    /// The only choice.
    #[default]
    System,
}

/// A running announcement.
#[derive(Debug)]
pub(crate) struct Announcement {
    #[cfg(target_os = "linux")]
    advertiser: curvyo_dnssd_io::Advertiser,
}

impl Announcement {
    /// Starts announcing `plan` when it says so. Without D-Bus or Avahi the reason is logged once
    /// as `advertise-unavailable` and the server runs on.
    #[cfg(target_os = "linux")]
    pub(crate) fn start(plan: &Plan, bus: Bus, log: &Log) -> Option<Self> {
        let Plan::Announce { name, port, url } = plan else {
            return None;
        };
        let txt = cloud::txt_strings(name, curvyo_sync_core::PROTOCOL_VERSION.into(), url).ok()?;
        let service = curvyo_dnssd_io::Announcement {
            service_type: cloud::SERVICE_TYPE.to_owned(),
            label: cloud::instance_label(name).to_owned(),
            port: *port,
            txt,
        };
        let log = log.clone();
        let advertiser = curvyo_dnssd_io::Advertiser::start(service, bus, move |reason| {
            log.line(&format!("advertise-unavailable: {reason}"));
        });
        Some(Self { advertiser })
    }

    /// Without Avahi there is nothing to start: one line says so.
    #[cfg(not(target_os = "linux"))]
    pub(crate) fn start(plan: &Plan, _bus: Bus, log: &Log) -> Option<Self> {
        if matches!(plan, Plan::Announce { .. }) {
            log.line("advertise-unavailable: not supported on this platform");
        }
        None
    }

    /// Frees the registration before the server exits (criterion 14 of `0173`).
    pub(crate) fn stop(self) {
        #[cfg(target_os = "linux")]
        self.advertiser.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(settings: &[(&str, &str)]) -> Config {
        let settings: Vec<(String, String)> = settings
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        Config::from_args_and_env(Vec::new(), move |key| {
            settings
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.clone())
        })
        .unwrap()
    }

    fn announce(name: &str, port: u16, url: &str) -> Plan {
        Plan::Announce {
            name: name.to_owned(),
            port,
            url: url.to_owned(),
        }
    }

    /// Criterion 130: with a public URL the cloud announces that URL and its port; without one it
    /// announces nothing, and never the plain port.
    #[test]
    fn only_a_public_url_is_announced() {
        assert_eq!(plan(&config(&[])), Plan::NoPublicUrl);
        assert_eq!(
            plan(&config(&[("CURVYO_SYNC_PUBLIC_URL", "https://cloud.lan")])),
            announce("cloud.lan", 443, "https://cloud.lan")
        );
        assert_eq!(
            plan(&config(&[
                ("CURVYO_SYNC_PUBLIC_URL", "https://cloud.lan:8443"),
                ("CURVYO_SYNC_NAME", "Workshop"),
                ("CURVYO_SYNC_LISTEN", "127.0.0.1:8787"),
            ])),
            announce("Workshop", 8443, "https://cloud.lan:8443")
        );
    }

    #[test]
    fn discovery_off_announces_nothing() {
        let off = config(&[
            ("CURVYO_SYNC_PUBLIC_URL", "https://cloud.lan"),
            ("CURVYO_SYNC_DISCOVERY", "false"),
        ]);
        assert_eq!(plan(&off), Plan::Off);
    }

    /// A loopback address is useless to another machine: nothing is announced, and the start line
    /// says why.
    #[test]
    fn a_loopback_public_url_announces_nothing() {
        let local = config(&[("CURVYO_SYNC_PUBLIC_URL", "http://localhost:8787")]);
        assert_eq!(plan(&local), Plan::ThisComputer);
        assert!(
            plan(&local)
                .start_line()
                .unwrap()
                .contains("this computer only")
        );
    }

    #[test]
    fn the_start_line_says_what_is_announced() {
        let line = plan(&config(&[("CURVYO_SYNC_PUBLIC_URL", "https://cloud.lan")]))
            .start_line()
            .unwrap();
        assert_eq!(
            line,
            "discovery: announcing _curvyo-cloud._tcp as \"cloud.lan\" at https://cloud.lan \
             (port 443), with txtvers, proto, name and url"
        );
        assert_eq!(Plan::NoPublicUrl.start_line(), None);
    }

    #[test]
    fn a_url_too_long_for_a_record_is_not_announced() {
        let long = format!("https://{}.example.org", "a".repeat(240));
        let c = config(&[("CURVYO_SYNC_PUBLIC_URL", long.as_str())]);
        assert_eq!(plan(&c), Plan::UrlTooLong);
    }
}
