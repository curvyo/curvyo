//! The `[[oidc]]` and `[[admin]]` tables: every key, limit and message (plan task B1.2).

use std::fmt::Write as _;

use curvyo_account_core::AdminName;

use super::*;
use crate::config::Config;

/// A config file with `text` and a secret file `kc.secret` holding `secret`, in a directory that
/// lives as long as the returned guard.
fn config(text: &str, secret: &[u8]) -> (tempfile::TempDir, Result<Config, ConfigError>) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("kc.secret"), secret).unwrap();
    let text = text.replace("SECRET", dir.path().join("kc.secret").to_str().unwrap());
    let path = dir.path().join("cloud.toml");
    std::fs::write(&path, text).unwrap();
    let args = vec!["--config".to_owned(), path.to_str().unwrap().to_owned()];
    let result = Config::from_args_and_env(args, |_| None);
    (dir, result)
}

const KC: &str = "[[oidc]]\nid = \"keycloak\"\nname = \"Keycloak\"\nissuer = \"https://id.example.org/realms/main\"\nclient_id = \"curvyo\"\nclient_secret_file = \"SECRET\"\n";

fn error_of(text: &str) -> String {
    match config(text, b"s3cret\n").1 {
        Err(e) => e.to_string(),
        Ok(_) => panic!("accepted: {text}"),
    }
}

#[test]
fn no_table_means_no_provider_and_no_admin() {
    let (_dir, config) = config("", b"");
    let config = config.unwrap();
    assert!(config.oidc.is_empty() && config.admins.is_empty());
}

#[test]
fn a_provider_with_the_required_keys_has_the_defaults() {
    let (_dir, config) = config(KC, b"s3cret\r\n");
    let provider = config.unwrap().oidc.remove(0);
    assert_eq!(provider.id.as_str(), "keycloak");
    assert_eq!(provider.name, "Keycloak");
    assert_eq!(provider.issuer, "https://id.example.org/realms/main");
    assert_eq!(provider.client_id, "curvyo");
    assert_eq!(
        provider.client_secret.expose(),
        "s3cret",
        "one trailing \\r\\n is cut"
    );
    assert_eq!(provider.scopes, ["openid"]);
    assert_eq!(
        (
            provider.email_domain,
            provider.group_claim,
            provider.allow_group
        ),
        (None, None, None)
    );
}

/// The secret never reaches a `Debug` print (`Config` derives it).
#[test]
fn the_client_secret_does_not_print() {
    let (_dir, config) = config(KC, b"hunter2\n");
    let printed = format!("{:?}", config.unwrap());
    assert!(!printed.contains("hunter2"), "{printed}");
    assert!(printed.contains("[secret]"));
}

#[test]
fn the_secret_file_is_one_to_4096_bytes_with_one_trailing_newline_cut() {
    for (bytes, ok) in [
        (&b"a"[..], true),
        (b"a\n", true),
        (b"a\n\n", true),
        (b"", false),
        (b"\n", false),
        (b"\r\n", false),
        (&vec![b'a'; 4096][..], true),
        (&vec![b'a'; 4097][..], false),
        (b"\xff\xfe", false),
    ] {
        let (_dir, result) = config(KC, bytes);
        assert_eq!(result.is_ok(), ok, "{bytes:?}");
    }
    let (_dir, config) = config(KC, b"a\n\n");
    assert_eq!(config.unwrap().oidc[0].client_secret.expose(), "a\n");
}

/// The text names the key and the provider, never the secret's content.
#[test]
fn an_unreadable_secret_file_is_named_without_its_content() {
    let text = KC.replace("SECRET", "/nonexistent/keycloak.secret");
    let message = match config(&text, b"s3cret").1 {
        Err(e) => e.to_string(),
        Ok(_) => panic!("accepted"),
    };
    assert_eq!(
        message,
        "[[oidc]] keycloak: cannot read client_secret_file /nonexistent/keycloak.secret (no such file)"
    );
    let empty = error_of(&format!("{KC}x = 1\n"));
    assert!(!empty.contains("s3cret"));
}

#[test]
fn the_issuer_is_https_or_loopback_http_without_query_or_fragment() {
    let with = |issuer: &str| {
        let text = KC.replace("https://id.example.org/realms/main", issuer);
        config(&text, b"s").1
    };
    for ok in [
        "https://id.example.org",
        "https://id.example.org/realms/main/",
        "https://id.example.org:8443/x",
        "http://localhost:8080/realms/test",
        "http://127.0.0.1:9000",
        "http://[::1]:9000/",
    ] {
        assert!(with(ok).is_ok(), "{ok}");
    }
    for bad in [
        "http://id.example.org",
        "http://localhost.evil.example",
        "ftp://id.example.org",
        "id.example.org",
        "HTTPS://id.example.org",
        "https://",
        "https://id.example.org/?a=b",
        "https://id.example.org/#x",
        "https://user@id.example.org",
        "https://id.example.org/a b",
        &format!("https://id.example.org/{}", "a".repeat(512)),
    ] {
        assert!(with(bad).is_err(), "{bad}");
    }
    assert_eq!(
        with("http://id.example.org").unwrap_err().to_string(),
        "[[oidc]] keycloak: issuer must be https (http only for localhost)"
    );
}

#[test]
fn an_id_is_1_to_32_of_a_z_0_9_dash_and_unique() {
    for bad in ["", "Key", "a_b", &"a".repeat(33)] {
        let message = error_of(&KC.replace("\"keycloak\"", &format!("\"{bad}\"")));
        assert!(
            message.starts_with("[[oidc]] entry 1: id must be"),
            "{message}"
        );
    }
    let twice = error_of(&format!("{KC}{KC}"));
    assert_eq!(twice, "[[oidc]] keycloak: the id is used twice");
}

#[test]
fn at_most_sixteen_providers_and_sixty_four_admins() {
    let many = |n: usize| {
        (0..n)
            .map(|i| KC.replace("keycloak", &format!("p{i}")))
            .collect::<String>()
    };
    assert!(config(&many(16), b"s").1.is_ok());
    assert_eq!(error_of(&many(17)), "at most 16 [[oidc]] entries");
    let admins = |n: usize| {
        let mut text = String::new();
        for i in 0..n {
            let _ = write!(
                text,
                "[[admin]]\nprovider = \"keycloak\"\nsubject = \"s{i}\"\n"
            );
        }
        text
    };
    assert!(config(&format!("{KC}{}", admins(64)), b"s").1.is_ok());
    assert_eq!(
        error_of(&format!("{KC}{}", admins(65))),
        "at most 64 [[admin]] entries"
    );
}

#[test]
fn name_client_id_and_keys_are_checked() {
    for (from, to) in [
        ("name = \"Keycloak\"", "name = \"\""),
        (
            "name = \"Keycloak\"",
            &format!("name = \"{}\"", "n".repeat(65)),
        ),
        ("name = \"Keycloak\"", "name = \"a\\u0007b\""),
        ("client_id = \"curvyo\"", "client_id = \"\""),
        ("client_id = \"curvyo\"", "client_id = \"caf\u{e9}\""),
        (
            "client_id = \"curvyo\"",
            &format!("client_id = \"{}\"", "c".repeat(256)),
        ),
        ("client_id = \"curvyo\"", "client_id = 5"),
    ] {
        assert!(config(&KC.replace(from, to), b"s").1.is_err(), "{to}");
    }
    assert!(
        config(
            &KC.replace(
                "name = \"Keycloak\"",
                &format!("name = \"{}\"", "n".repeat(64))
            ),
            b"s"
        )
        .1
        .is_ok()
    );
    assert_eq!(
        error_of(&format!("{KC}colour = \"red\"\n")),
        "[[oidc]] entry 1: unknown key colour"
    );
    for missing in ["id", "name", "issuer", "client_id", "client_secret_file"] {
        let mut text = String::new();
        for line in KC.lines().filter(|l| !l.starts_with(missing)) {
            text.push_str(line);
            text.push('\n');
        }
        let message = error_of(&text);
        assert!(
            message.contains(&format!("{missing} is missing")),
            "{message}"
        );
    }
}

#[test]
fn scopes_start_with_openid_and_email_joins_an_email_domain() {
    let scopes = |extra: &str| {
        config(&format!("{KC}{extra}\n"), b"s")
            .1
            .map(|c| c.oidc[0].scopes.clone())
    };
    assert_eq!(
        scopes("scopes = [\"profile\", \"groups\"]").unwrap(),
        ["openid", "profile", "groups"]
    );
    assert_eq!(
        scopes("scopes = [\"profile\", \"openid\"]").unwrap(),
        ["profile", "openid"]
    );
    assert_eq!(
        scopes("scopes = [\"openid\", \"openid\"]").unwrap(),
        ["openid"]
    );
    assert_eq!(
        scopes("email_domain = \"Example.ORG\"").unwrap(),
        ["openid", "email"]
    );
    assert_eq!(
        scopes("scopes = [\"email\"]\nemail_domain = \"example.org\"").unwrap(),
        ["openid", "email"]
    );
    for bad in [
        "scopes = [\"a b\"]",
        "scopes = [\"\"]",
        "scopes = [\"a\\\"b\"]",
        "scopes = [1]",
        "scopes = \"openid\"",
    ] {
        assert!(scopes(bad).is_err(), "{bad}");
    }
}

#[test]
fn the_filters_are_checked() {
    let config_of = |extra: &str| config(&format!("{KC}{extra}\n"), b"s").1;
    let provider = config_of(
        "email_domain = \"Example.ORG\"\ngroup_claim = \"groups\"\nallow_group = \"curvyo-users\"",
    )
    .unwrap()
    .oidc
    .remove(0);
    assert_eq!(provider.email_domain.as_deref(), Some("example.org"));
    assert_eq!(provider.group_claim.as_deref(), Some("groups"));
    assert_eq!(provider.allow_group.as_deref(), Some("curvyo-users"));
    for bad in [
        "email_domain = \"\"",
        "email_domain = \"a@b\"",
        "email_domain = \"b\u{fc}cher.de\"",
        "group_claim = \"\"",
        "allow_group = \"x\"",
    ] {
        assert!(config_of(bad).is_err(), "{bad}");
    }
    assert_eq!(
        error_of(&format!("{KC}allow_group = \"x\"\n")),
        "[[oidc]] keycloak: allow_group needs group_claim"
    );
}

#[test]
fn an_admin_names_a_provider_and_exactly_one_of_subject_or_group() {
    let groups = format!("{KC}group_claim = \"groups\"\n");
    let (_dir, loaded) = config(
        &format!(
            "{groups}[[admin]]\nprovider = \"keycloak\"\nsubject = \"f81d\"\n[[admin]]\nprovider = \"keycloak\"\ngroup = \"curvyo-admins\"\n"
        ),
        b"s",
    );
    let admins = loaded.unwrap().admins;
    assert!(matches!(&admins[0], AdminName::Subject { subject, .. } if subject == "f81d"));
    assert!(matches!(&admins[1], AdminName::Group { group, .. } if group == "curvyo-admins"));
    assert_eq!(
        error_of(&format!(
            "{KC}[[admin]]\nprovider = \"kc\"\nsubject = \"x\"\n"
        )),
        "[[admin]] names provider \"kc\", which no [[oidc]] entry defines"
    );
    for (entry, why) in [
        (
            "provider = \"keycloak\"",
            "give exactly one of subject or group",
        ),
        (
            "provider = \"keycloak\"\nsubject = \"a\"\ngroup = \"b\"",
            "give exactly one of subject or group",
        ),
        (
            "provider = \"keycloak\"\ngroup = \"admins\"",
            "a group entry needs group_claim in the [[oidc]] entry",
        ),
        (
            "provider = \"keycloak\"\nsubject = \"\"",
            "subject must be 1 to 255 characters",
        ),
        (
            "provider = \"keycloak\"\nsubject = \"a\\nb\"",
            "subject must be 1 to 255 characters",
        ),
        ("subject = \"a\"", "provider is missing"),
        (
            "provider = \"keycloak\"\nsubject = \"a\"\nrole = \"x\"",
            "unknown key role",
        ),
    ] {
        let message = error_of(&format!("{KC}[[admin]]\n{entry}\n"));
        assert!(message.contains(why), "{entry}: {message}");
    }
    assert!(
        config(
            &format!(
                "{KC}[[admin]]\nprovider = \"keycloak\"\nsubject = \"{}\"\n",
                "s".repeat(255)
            ),
            b"s"
        )
        .1
        .is_ok()
    );
}

/// A table of the wrong kind and the keys of the other tables are refused at the file's level.
#[test]
fn the_tables_must_be_lists_of_tables_and_have_no_environment_form() {
    assert!(config("oidc = 3", b"s").1.is_err());
    assert!(config("admin = [1]", b"s").1.is_err());
    let (_dir, config) = config("[[oidc]]\nid = 1\n", b"s");
    assert!(config.is_err());
    let env_only = Config::from_args_and_env(Vec::new(), |key| {
        (key == "CURVYO_SYNC_OIDC").then(|| "x".to_owned())
    })
    .unwrap();
    assert!(
        env_only.oidc.is_empty(),
        "no environment variable reads a provider"
    );
}

/// The operator's command does not read the secret files.
#[test]
fn the_command_does_not_read_secret_files() {
    let text = KC.replace("SECRET", "/nonexistent/secret");
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("cloud.toml");
    std::fs::write(&path, text).unwrap();
    let args = vec!["--config".to_owned(), path.to_str().unwrap().to_owned()];
    assert!(Config::from_args_and_env(args.clone(), |_| None).is_err());
    let config = Config::for_command(args, |_| None).unwrap();
    assert_eq!(config.oidc[0].client_secret.expose(), "");
}
