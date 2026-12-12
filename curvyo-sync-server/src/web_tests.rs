//! Path rules of the web directory: traversal plain and encoded, links out, hidden files,
//! unknown types, the version check and the cache rules.

use super::*;

const VERSION: &str = "0.1.0";

/// A web directory of `version` with an index, a hashed asset, a font and a file of an unknown
/// type, next to a secret outside it.
fn web_dir(version: &str) -> (tempfile::TempDir, PathBuf) {
    let top = tempfile::tempdir().unwrap();
    let web = top.path().join("web");
    std::fs::create_dir_all(web.join("assets")).unwrap();
    std::fs::create_dir_all(web.join("fonts")).unwrap();
    std::fs::write(web.join(VERSION_FILE), format!("{version}\n")).unwrap();
    std::fs::write(web.join(INDEX), "<!doctype html>").unwrap();
    std::fs::write(web.join("assets/index-BVbJ_G1j.js"), "js").unwrap();
    std::fs::write(web.join("fonts/a b.otf"), "otf").unwrap();
    std::fs::write(web.join("notes.exe"), "x").unwrap();
    std::fs::write(web.join(".env"), "x").unwrap();
    std::fs::write(top.path().join("secret.txt"), "secret").unwrap();
    (top, web)
}

fn file_of(resolved: Resolved) -> WebFile {
    match resolved {
        Resolved::File(file) => file,
        other => panic!("not a file: {other:?}"),
    }
}

#[test]
fn the_index_and_files_are_served_with_their_type_and_cache_rule() {
    let (_top, web) = web_dir(VERSION);
    let (app, found) = WebApp::open(&web, VERSION);
    assert_eq!(found, Found::Ready);
    let index = file_of(app.resolve("/"));
    assert!(index.path.ends_with(INDEX));
    assert_eq!(index.content_type, "text/html; charset=utf-8");
    assert_eq!(index.cache_control, CACHE_OTHER);
    assert_eq!(
        file_of(app.resolve("/index.html")).cache_control,
        CACHE_OTHER
    );
    let script = file_of(app.resolve("/assets/index-BVbJ_G1j.js"));
    assert_eq!(script.content_type, "text/javascript; charset=utf-8");
    assert_eq!(script.cache_control, CACHE_HASHED);
    let font = file_of(app.resolve("/fonts/a%20b.otf"));
    assert_eq!(font.content_type, "font/otf");
    assert_eq!(font.cache_control, CACHE_OTHER);
    assert_eq!(
        file_of(app.resolve("/version.txt")).content_type,
        "text/plain; charset=utf-8"
    );
}

/// No path leaves the directory: `..` plain or encoded, an encoded slash or backslash, a NUL, a
/// hidden file, an absolute path and a broken escape are all "not found".
#[test]
fn traversal_plain_and_encoded_is_not_found() {
    let (_top, web) = web_dir(VERSION);
    let (app, _) = WebApp::open(&web, VERSION);
    for path in [
        "/../secret.txt",
        "/assets/../../secret.txt",
        "/%2e%2e/secret.txt",
        "/%2E%2E/secret.txt",
        "/..%2fsecret.txt",
        "/..%2Fsecret.txt",
        "/..%5csecret.txt",
        "/assets%2f..%2f..%2fsecret.txt",
        "/%252e%252e/secret.txt",
        "/./index.html",
        "//index.html",
        "/index.html%00.js",
        "/.env",
        "/%2eenv",
        "/assets/",
        "/assets",
        "/fonts/a%2",
        "/fonts/%ff.otf",
        "/fonts/%+1.otf",
        "/fonts/%-1.otf",
        "secret.txt",
        "/C:/secret.txt",
    ] {
        assert_eq!(app.resolve(path), Resolved::NotFound, "{path}");
    }
}

#[test]
fn an_unknown_type_and_a_missing_file_are_not_found() {
    let (_top, web) = web_dir(VERSION);
    let (app, _) = WebApp::open(&web, VERSION);
    assert_eq!(app.resolve("/notes.exe"), Resolved::NotFound);
    assert_eq!(app.resolve("/missing.js"), Resolved::NotFound);
}

/// A link inside the directory to a file outside it is not followed; a link that stays inside is.
#[cfg(unix)]
#[test]
fn a_link_out_of_the_directory_is_not_followed() {
    let (top, web) = web_dir(VERSION);
    std::os::unix::fs::symlink(top.path().join("secret.txt"), web.join("leak.txt")).unwrap();
    std::os::unix::fs::symlink(top.path(), web.join("up")).unwrap();
    std::os::unix::fs::symlink(web.join(INDEX), web.join("home.html")).unwrap();
    let (app, _) = WebApp::open(&web, VERSION);
    assert_eq!(app.resolve("/leak.txt"), Resolved::NotFound);
    assert_eq!(app.resolve("/up/secret.txt"), Resolved::NotFound);
    assert!(file_of(app.resolve("/home.html")).path.ends_with(INDEX));
}

/// A web directory reached through a link is served (the image's `/usr/share` may be one).
#[cfg(unix)]
#[test]
fn a_linked_web_directory_is_served() {
    let (top, web) = web_dir(VERSION);
    let link = top.path().join("current");
    std::os::unix::fs::symlink(&web, &link).unwrap();
    let (app, found) = WebApp::open(&link, VERSION);
    assert_eq!(found, Found::Ready);
    file_of(app.resolve("/"));
}

/// A missing directory, a missing `version.txt` or another version serve only the notice.
#[test]
fn a_missing_or_foreign_web_app_serves_the_notice() {
    let (_top, web) = web_dir("0.0.9");
    let (app, found) = WebApp::open(&web, VERSION);
    assert_eq!(found, Found::OtherVersion);
    assert_eq!(app.resolve("/"), Resolved::Notice);
    assert_eq!(app.resolve("/assets/index-BVbJ_G1j.js"), Resolved::Notice);
    let (app, found) = WebApp::open(&web.join("nothing"), VERSION);
    assert_eq!(found, Found::Missing);
    assert_eq!(app.resolve("/"), Resolved::Notice);
    std::fs::remove_file(web.join(VERSION_FILE)).unwrap();
    assert_eq!(WebApp::open(&web, VERSION).1, Found::Missing);
}

#[test]
fn only_hashed_names_in_assets_are_immutable() {
    for (path, rule) in [
        ("assets/index-BVbJ_G1j.js", CACHE_HASHED),
        ("assets/curvyo_editor_wasm_bg-CSStkGl9.wasm", CACHE_HASHED),
        ("assets/index.js", CACHE_OTHER),
        ("assets/index-abc.js", CACHE_OTHER),
        ("fonts/index-BVbJ_G1j.js", CACHE_OTHER),
        ("index.html", CACHE_OTHER),
    ] {
        assert_eq!(cache_control(Path::new(path)), rule, "{path}");
    }
}
