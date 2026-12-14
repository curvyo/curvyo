//! The lines the server prints at start about sign-in (UX notes 14.7): whether login is on, why
//! not, and whether anybody is admin. No token, claim value or client address is ever in them.

use curvyo_account_core::{Login, UnixTime};

use crate::config::Config;

/// The lines for `config`, the stored login `setting` with the grace's end `grace_end` (set while
/// login is required) and the time `now`, to print after the public URL.
pub(crate) fn lines(
    config: &Config,
    setting: Login,
    (grace_end, now): (Option<UnixTime>, UnixTime),
) -> Vec<String> {
    let ids: Vec<&str> = config.oidc.iter().map(|p| p.id.as_str()).collect();
    if ids.is_empty() {
        return match setting {
            Login::Optional | Login::Required => {
                vec!["login off: no OpenID provider is configured".to_owned()]
            }
            Login::Off => Vec::new(),
        };
    }
    let list = ids.join(", ");
    let mut lines = Vec::new();
    match &config.public_url {
        Some(url) if url.is_https() => lines.push(match setting {
            Login::Optional => format!("login optional; sign-in with {list}"),
            Login::Required => {
                let end = grace_end.unwrap_or(UnixTime(0));
                let (verb, date) = if now < end {
                    ("sync until", end.day())
                } else {
                    ("are refused since", end.day())
                };
                format!(
                    "login required; sign-in with {list}; rooms without an account {verb} {date}"
                )
            }
            Login::Off if ids.len() == 1 => format!(
                "login off; OpenID provider {list} is configured (admin settings set login \
                 optional turns sign-in on)"
            ),
            Login::Off => format!(
                "login off; OpenID providers {list} are configured (admin settings set login \
                 optional turns sign-in on)"
            ),
        }),
        other => {
            let url = other
                .as_ref()
                .map_or_else(|| "it is not set".to_owned(), |u| format!("it is {u}"));
            lines.push(format!(
                "login off: sign-in needs an https public_url ({url})"
            ));
        }
    }
    if config.admins.is_empty() {
        lines.push(
            "no admin named: nobody is admin; name one in an [[admin]] entry and restart (admin \
             identities lists refused sign-ins with their subjects)"
                .to_owned(),
        );
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(extra: &str, admin: bool) -> Config {
        let dir = tempfile::tempdir().unwrap();
        let secret = dir.path().join("s");
        std::fs::write(&secret, "x").unwrap();
        let provider = |id: &str| {
            format!(
                "[[oidc]]\nid = \"{id}\"\nname = \"N\"\nissuer = \"https://id.example.org\"\nclient_id = \"c\"\nclient_secret_file = \"{}\"\n",
                secret.display()
            )
        };
        let mut text = String::new();
        if let Some(rest) = extra.strip_prefix("providers:") {
            let (ids, settings) = rest.split_once('|').unwrap();
            text.push_str(settings);
            text.push('\n');
            for id in ids.split(',').filter(|i| !i.is_empty()) {
                text.push_str(&provider(id));
            }
        }
        if admin {
            text.push_str("[[admin]]\nprovider = \"keycloak\"\nsubject = \"s\"\n");
        }
        let path = dir.path().join("cloud.toml");
        std::fs::write(&path, text).unwrap();
        Config::from_args_and_env(
            vec!["--config".to_owned(), path.display().to_string()],
            |_| None,
        )
        .unwrap()
    }

    const HTTPS: &str = "public_url = \"https://cloud.example.org\"";
    const NOW: (Option<UnixTime>, UnixTime) = (None, UnixTime(1_797_235_200));

    /// The UX table, row by row.
    #[test]
    fn the_start_lines_follow_the_table() {
        let none = config("providers:|", false);
        assert_eq!(lines(&none, Login::Off, NOW), Vec::<String>::new());
        assert_eq!(
            lines(&none, Login::Optional, NOW),
            ["login off: no OpenID provider is configured"]
        );
        let one = config(&format!("providers:keycloak|{HTTPS}"), true);
        assert_eq!(
            lines(&one, Login::Off, NOW),
            [
                "login off; OpenID provider keycloak is configured (admin settings set login optional turns sign-in on)"
            ]
        );
        assert_eq!(
            lines(&one, Login::Optional, NOW),
            ["login optional; sign-in with keycloak"]
        );
        let two = config(&format!("providers:keycloak,authentik|{HTTPS}"), true);
        assert_eq!(
            lines(&two, Login::Off, NOW),
            [
                "login off; OpenID providers keycloak, authentik are configured (admin settings set login optional turns sign-in on)"
            ]
        );
        assert_eq!(
            lines(&two, Login::Optional, NOW),
            ["login optional; sign-in with keycloak, authentik"]
        );
    }

    /// UX notes 15.11: required says until when rooms without an account sync, or since when they
    /// are refused.
    #[test]
    fn a_required_login_says_what_happens_to_rooms_without_an_account() {
        let one = config(&format!("providers:keycloak|{HTTPS}"), true);
        let end = Some(UnixTime(1_799_798_400));
        assert_eq!(
            lines(&one, Login::Required, (end, UnixTime(1_797_235_200))),
            [
                "login required; sign-in with keycloak; rooms without an account sync until 2027-01-13"
            ]
        );
        assert_eq!(
            lines(&one, Login::Required, (end, UnixTime(1_799_798_400))),
            [
                "login required; sign-in with keycloak; rooms without an account are refused since 2027-01-13"
            ]
        );
        let none = config("providers:|", false);
        assert_eq!(
            lines(&none, Login::Required, (end, UnixTime(0))),
            ["login off: no OpenID provider is configured"]
        );
    }

    #[test]
    fn without_an_https_public_url_login_is_off_and_says_why() {
        let unset = config("providers:keycloak|", true);
        let expected = ["login off: sign-in needs an https public_url (it is not set)"];
        assert_eq!(lines(&unset, Login::Off, NOW), expected);
        assert_eq!(lines(&unset, Login::Optional, NOW), expected);
        let http = config(
            "providers:keycloak|public_url = \"http://localhost:8787\"",
            true,
        );
        assert_eq!(
            lines(&http, Login::Optional, NOW),
            ["login off: sign-in needs an https public_url (it is http://localhost:8787)"]
        );
    }

    #[test]
    fn a_provider_without_an_admin_says_nobody_is_admin() {
        let one = config(&format!("providers:keycloak|{HTTPS}"), false);
        let lines = lines(&one, Login::Off, NOW);
        assert_eq!(lines.len(), 2);
        assert_eq!(
            lines[1],
            "no admin named: nobody is admin; name one in an [[admin]] entry and restart (admin identities lists refused sign-ins with their subjects)"
        );
        let none = config("providers:|", false);
        assert!(
            super::lines(&none, Login::Optional, NOW)
                .iter()
                .all(|l| !l.contains("no admin"))
        );
    }
}
