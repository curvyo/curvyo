//! `specs/cac8` slice 4, C37: `curvyoctl tools print` and `tools apply <file>` run in process
//! against a connector; one test per verb, a member's "Owner required", no wall-time sleeps.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{Computer, Connector, app_pairs, code_of, computer, connector};
use curvyo_connector_io::spki::SpkiHash;
use serde_json::{Value, json};

fn rig() -> (Connector, Computer) {
    let connector = connector();
    let mut marc = computer("marc-laptop");
    marc.setup(&connector);
    (connector, marc)
}

fn write(marc: &Computer, name: &str, table: &Value) -> String {
    let path = marc.home.path().join(name);
    std::fs::write(&path, serde_json::to_string_pretty(table).unwrap()).unwrap();
    path.display().to_string()
}

fn table(rows: &[(u64, &str)]) -> Value {
    json!({
        "format": 1,
        "tools": rows
            .iter()
            .map(|(number, name)| json!({ "number": number, "name": name, "tool_id": name }))
            .collect::<Vec<_>>(),
    })
}

/// C37: `print` shows nothing while the connector holds no table, then the stored table as
/// JSON that `apply` takes back unchanged.
#[test]
fn c37_print_shows_nothing_without_a_table_and_the_stored_table_after() {
    let (_connector, mut marc) = rig();
    assert_eq!(marc.ok(&["tools", "print"]), "");
    let file = write(
        &marc,
        "t.json",
        &table(&[(5, "Flat 3 mm"), (7, "Drill 2 mm")]),
    );
    assert_eq!(marc.ok(&["tools", "apply", &file]), "");
    let printed = marc.ok(&["tools", "print"]);
    let held: Value = serde_json::from_str(&printed).unwrap();
    assert_eq!(held, table(&[(5, "Flat 3 mm"), (7, "Drill 2 mm")]));
    // The printed text is a file `apply` takes again, over the table it came from.
    let again = marc.home.path().join("again.json");
    std::fs::write(&again, &printed).unwrap();
    assert_eq!(
        marc.ok(&["tools", "apply", &again.display().to_string()]),
        ""
    );
}

/// C37: `apply` reads the base itself just before the set, so a second file stores over the
/// first without any stale-base refusal.
#[test]
fn c37_apply_stores_over_the_table_it_has_just_read() {
    let (_connector, mut marc) = rig();
    let first = write(&marc, "a.json", &table(&[(5, "Flat 3 mm")]));
    let second = write(&marc, "b.json", &table(&[(6, "Ball 4 mm")]));
    marc.ok(&["tools", "apply", &first]);
    marc.ok(&["tools", "apply", &second]);
    let held: Value = serde_json::from_str(&marc.ok(&["tools", "print"])).unwrap();
    assert_eq!(held, table(&[(6, "Ball 4 mm")]));
}

/// C35, C37: a rule the table breaks is printed on stderr in the connector's words, path first,
/// exit 1, and nothing is stored; an unreadable or non-JSON file is refused before any call.
#[test]
fn c37_a_refusal_names_the_path_and_stores_nothing() {
    let (_connector, mut marc) = rig();
    let kept = write(&marc, "ok.json", &table(&[(5, "Flat 3 mm")]));
    marc.ok(&["tools", "apply", &kept]);
    let bad = write(&marc, "bad.json", &table(&[(5, "A"), (5, "B")]));
    let ran = marc.run(&["tools", "apply", &bad]);
    assert_eq!(ran.code, 1, "{ran:?}");
    assert_eq!(ran.out, "");
    assert_eq!(
        ran.err,
        "curvyoctl: tools[1].number: 5 is used by tools[0]\n"
    );
    let held: Value = serde_json::from_str(&marc.ok(&["tools", "print"])).unwrap();
    assert_eq!(held, table(&[(5, "Flat 3 mm")]));
    let missing = marc.home.path().join("missing.json").display().to_string();
    assert_eq!(marc.run(&["tools", "apply", &missing]).code, 1);
    let text = marc.home.path().join("text.json");
    std::fs::write(&text, "not json").unwrap();
    let ran = marc.run(&["tools", "apply", &text.display().to_string()]);
    assert_eq!(ran.code, 1);
    assert!(ran.err.contains("not JSON"), "{}", ran.err);
}

/// C37: a member prints the table; `apply` says "Owner required" and stores nothing.
#[test]
fn c37_a_member_prints_and_is_told_owner_required_on_apply() {
    let (connector, mut marc) = rig();
    let file = write(&marc, "t.json", &table(&[(5, "Flat 3 mm")]));
    marc.ok(&["tools", "apply", &file]);
    let code = code_of(&marc.ok(&["pair", "--name", "Phone"]));
    let token = app_pairs(&connector, &code);
    // A computer that holds a member's token: `login` takes owners only, so it is stored by hand.
    let mut member = computer("member-laptop");
    let spki: SpkiHash = connector.server.spki();
    member
        .ctx
        .known()
        .put(curvyo_connector_ctl::Known {
            name: "workshop-laser".into(),
            address: connector.address(),
            spki_sha256: spki.to_hex(),
        })
        .unwrap();
    let record = json!({ "format": 1, "token": token.to_hex().to_string() });
    member
        .ctx
        .store()
        .unwrap()
        .set(
            &format!("curvyoctl/{}", spki.to_hex()),
            record.to_string().as_bytes(),
        )
        .unwrap();
    let held: Value = serde_json::from_str(&member.ok(&["tools", "print"])).unwrap();
    assert_eq!(held, table(&[(5, "Flat 3 mm")]));
    let other = write(&member, "o.json", &table(&[(9, "Other")]));
    let ran = member.run(&["tools", "apply", &other]);
    assert_eq!(ran.code, 1, "{ran:?}");
    assert_eq!(ran.err, "curvyoctl: Owner required\n");
    let held: Value = serde_json::from_str(&marc.ok(&["tools", "print"])).unwrap();
    assert_eq!(held, table(&[(5, "Flat 3 mm")]));
}

/// UX 11.11 usage errors exit 2.
#[test]
fn c37_usage_errors_exit_two() {
    let (_connector, mut marc) = rig();
    for line in [vec!["tools"], vec!["tools", "apply"], vec!["tools", "frob"]] {
        assert_eq!(marc.run(&line).code, 2, "{line:?}");
    }
}
