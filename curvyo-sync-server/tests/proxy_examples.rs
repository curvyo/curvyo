//! The proxy examples of `docs/guides/proxy-examples/` (ADR 49wc decision 8, `specs/yccg-cloud`
//! W4a, W4b) parse and carry what the guide promises: the server's settings are accepted by the
//! server itself, the TOML files parse, the nginx and Caddy files are well-formed, and every
//! example keeps the hop on loopback with the headers and timeouts ADR 49wc decision 8 lists.
//! The files run against real proxies only in the nightly workflow `proxy-examples.yml`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};

use curvyo_sync_server::Config;

fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/guides/proxy-examples")
}

fn read(file: &str) -> String {
    std::fs::read_to_string(examples().join(file)).unwrap_or_else(|e| panic!("{file}: {e}"))
}

/// The lines without comments and blank lines.
fn statements(text: &str) -> Vec<String> {
    text.lines()
        .map(|line| line.split('#').next().unwrap_or("").trim().to_owned())
        .filter(|line| !line.is_empty())
        .collect()
}

/// Braces balance and never close more than they opened.
fn assert_braces(file: &str, text: &str) {
    let mut depth = 0i32;
    for line in statements(text) {
        for c in line.chars() {
            depth += match c {
                '{' => 1,
                '}' => -1,
                _ => 0,
            };
            assert!(depth >= 0, "{file}: a `}}` closes nothing");
        }
    }
    assert_eq!(depth, 0, "{file}: braces do not balance");
}

/// An nginx file: balanced blocks, every statement ends with `;`, `{` or `}`, and the
/// directives of ADR 49wc decision 8.
fn assert_nginx(file: &str) {
    let text = read(file);
    assert_braces(file, &text);
    for line in statements(&text) {
        assert!(
            line.ends_with(';') || line.ends_with('{') || line.ends_with('}'),
            "{file}: `{line}` is not a statement"
        );
    }
    for directive in [
        "proxy_pass http://127.0.0.1:8787;",
        "proxy_http_version 1.1;",
        "proxy_set_header Upgrade $http_upgrade;",
        "proxy_set_header Connection \"upgrade\";",
        "proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;",
        "proxy_read_timeout 300s;",
        "proxy_send_timeout 300s;",
        "client_max_body_size 64m;",
        "ssl_protocols       TLSv1.2 TLSv1.3;",
    ] {
        assert!(
            statements(&text).iter().any(|line| line == directive),
            "{file}: `{directive}` is missing"
        );
    }
}

#[test]
fn the_server_settings_are_accepted_by_the_server_and_stay_on_loopback() {
    for file in ["cloud.toml", "kubernetes/cloud.toml"] {
        let path = examples().join(file);
        let config = Config::from_args_and_env(
            ["--config".to_owned(), path.to_str().unwrap().to_owned()],
            |_| None,
        )
        .unwrap_or_else(|e| panic!("{file}: {e}"));
        assert_eq!(config.listen, "127.0.0.1:8787".parse().unwrap(), "{file}");
        assert!(config.public_url.unwrap().is_https(), "{file}");
        let loopback: curvyo_sync_server::TrustedProxy = "127.0.0.1/32".parse().unwrap();
        assert!(config.trusted_proxies.contains(&loopback), "{file}");
        // A pod is not on the LAN: the Kubernetes example turns discovery off (criterion 5, ADR
        // 49wc decision 10); the host example leaves it on.
        assert_eq!(config.discovery, file != "kubernetes/cloud.toml", "{file}");
    }
}

#[test]
fn the_nginx_files_are_well_formed_and_complete() {
    assert_nginx("nginx/curvyo-cloud.conf");
    assert_nginx("kubernetes/default.conf");
}

#[test]
fn the_traefik_files_parse_and_route_to_loopback() {
    let fixed: toml::Table = read("traefik/traefik.toml").parse().unwrap();
    let websecure = &fixed["entryPoints"]["websecure"];
    assert_eq!(websecure["address"].as_str(), Some(":443"));
    assert!(websecure["forwardedHeaders"]["trustedIPs"].is_array());
    assert_eq!(
        websecure["transport"]["respondingTimeouts"]["readTimeout"].as_str(),
        Some("0s"),
        "traefik's 60 s default read deadline would cut a long WebSocket"
    );
    assert_eq!(
        fixed["providers"]["file"]["filename"].as_str(),
        Some("/etc/traefik/curvyo-cloud.toml")
    );
    let dynamic: toml::Table = read("traefik/curvyo-cloud.toml").parse().unwrap();
    let service = &dynamic["http"]["services"]["curvyo-cloud"]["loadBalancer"];
    assert_eq!(
        service["servers"][0]["url"].as_str(),
        Some("http://127.0.0.1:8787")
    );
    assert_eq!(
        dynamic["http"]["routers"]["curvyo-cloud"]["entryPoints"][0].as_str(),
        Some("websecure")
    );
}

#[test]
fn the_caddy_files_are_well_formed_and_proxy_to_loopback() {
    for file in ["caddy/Caddyfile", "caddy/Caddyfile.public"] {
        let text = read(file);
        assert_braces(file, &text);
        assert!(
            statements(&text).contains(&"reverse_proxy 127.0.0.1:8787".to_owned()),
            "{file}"
        );
    }
    assert!(statements(&read("caddy/Caddyfile")).contains(&"tls internal".to_owned()));
}

/// YAML has no parser in the workspace: the files are checked for tabs and for the lines that
/// keep the hop on loopback; the nightly workflow parses them with the real tools.
#[test]
fn the_compose_files_put_the_proxy_in_the_servers_namespace() {
    for file in [
        "compose/caddy.yaml",
        "compose/nginx.yaml",
        "compose/traefik.yaml",
    ] {
        let text = read(file);
        assert!(!text.contains('\t'), "{file}: a tab");
        let lines = statements(&text);
        for wanted in [
            "network_mode: \"service:cloud\"",
            "CURVYO_SYNC_LISTEN: \"127.0.0.1:8787\"",
            "CURVYO_SYNC_TRUSTED_PROXIES: \"127.0.0.1/32\"",
            "read_only: true",
        ] {
            assert!(lines.iter().any(|l| l == wanted), "{file}: `{wanted}`");
        }
        assert!(
            !text.contains("0.0.0.0"),
            "{file}: a wildcard listen address"
        );
        // Criterion 97: the published image at this version's `<major>.<minor>` tag.
        let minor = env!("CARGO_PKG_VERSION").rsplitn(2, '.').nth(1).unwrap();
        let image = format!("image: ghcr.io/curvyo/curvyo-sync-server:{minor}");
        assert!(lines.contains(&image), "{file}: `{image}`");
    }
}

/// adrs.md §e.2: the Caddy compose file mounts the settings file read-only and hands the client
/// secret over as a compose secret; the settings file is accepted as it stands and with its two
/// blocks uncommented.
#[test]
fn the_caddy_compose_file_carries_the_settings_file_and_the_secret() {
    let lines = statements(&read("compose/caddy.yaml"));
    for wanted in [
        "CURVYO_SYNC_CONFIG: \"/etc/curvyo-cloud/config.toml\"",
        "- cloud-data:/data",
        "- ./config.toml:/etc/curvyo-cloud/config.toml:ro",
        "- oidc-client-secret",
        "file: ./oidc-client-secret",
        "- \"80:80\"",
        "- \"443:443\"",
    ] {
        assert!(
            lines.iter().any(|l| l == wanted),
            "compose/caddy.yaml: `{wanted}`"
        );
    }
    let text = read("compose/config.toml");
    let dir = tempfile::tempdir().unwrap();
    let secret = dir.path().join("oidc-client-secret");
    std::fs::write(&secret, "s3cret\n").unwrap();
    let uncommented: String = text
        .lines()
        .map(|l| {
            l.strip_prefix("# ")
                .filter(|r| r.starts_with('[') || r.contains(" = "))
                .unwrap_or(l)
        })
        .collect::<Vec<_>>()
        .join("\n")
        .replace("/run/secrets/oidc-client-secret", secret.to_str().unwrap());
    for (name, body, providers) in [
        ("as it stands", text.clone(), 0),
        ("uncommented", uncommented, 1),
    ] {
        let path = dir.path().join("config.toml");
        std::fs::write(&path, body).unwrap();
        let config = Config::from_args_and_env(
            ["--config".to_owned(), path.to_str().unwrap().to_owned()],
            |_| None,
        )
        .unwrap_or_else(|e| panic!("compose/config.toml {name}: {e}"));
        assert_eq!(config.oidc.len(), providers, "{name}");
        assert_eq!(config.admins.len(), providers, "{name}");
    }
}

#[test]
fn the_kubernetes_example_has_the_sidecar_layout() {
    let file = "kubernetes/curvyo-cloud.yaml";
    let text = read(file);
    assert!(!text.contains('\t'), "{file}: a tab");
    let lines = statements(&text);
    for wanted in [
        "replicas: 1",
        "type: Recreate",
        "accessModes: [ReadWriteOnce]",
        "kind: Certificate",
        "kind: NetworkPolicy",
        "command: [/curvyo-sync-server, healthcheck]",
        "startupProbe:",
        "failureThreshold: 60",
        "app.kubernetes.io/component: controller",
        "image: nginxinc/nginx-unprivileged:1.27-alpine",
        "- containerPort: 8443",
        "nginx.ingress.kubernetes.io/backend-protocol: \"HTTPS\"",
        "nginx.ingress.kubernetes.io/proxy-ssl-verify: \"on\"",
        "nginx.ingress.kubernetes.io/proxy-ssl-secret: \"curvyo/curvyo-cloud-backend-tls\"",
        "nginx.ingress.kubernetes.io/proxy-ssl-name: \"curvyo-cloud.curvyo.svc\"",
        "nginx.ingress.kubernetes.io/proxy-ssl-server-name: \"on\"",
        "nginx.ingress.kubernetes.io/proxy-read-timeout: \"300\"",
        "nginx.ingress.kubernetes.io/proxy-send-timeout: \"300\"",
        "nginx.ingress.kubernetes.io/proxy-body-size: \"64m\"",
    ] {
        assert!(lines.iter().any(|l| l == wanted), "{file}: `{wanted}`");
    }
    let kustomization = read("kubernetes/kustomization.yaml");
    for file in ["cloud.toml", "default.conf", "curvyo-cloud.yaml"] {
        assert!(
            kustomization.contains(&format!("- {file}")),
            "kustomization: {file}"
        );
    }
}
