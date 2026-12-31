//! One scripted Loro history, exported many ways, has the same SHA-256 on every system
//! (`specs/s3ax-same-bytes-everywhere` criteria 8 and 9, ADR vtqk decision 16, Frage 3mp4).
//!
//! Twelve peers with fixed ids edit every container kind (plain maps built from a `HashMap`, nested
//! containers, text with styles, a movable list, a tree), sync three times, and one peer adds a
//! 300 KB text, a 20,000-item list, a 4,000-key map and three values over 64 KB. From that history
//! 84 outputs are hashed: the snapshot, the shallow snapshot at four versions, state only,
//! snapshot-at, the updates (all, from half, in a range), the JSON updates with and without peer
//! compression, the version vector and the frontiers, each from the original, a reloaded, a
//! shallow-imported and a forked document. `tests/fixtures/loro_bytes/hashes.txt` holds
//! `name sha256 length` per output. It is embedded, so the same comparison runs natively on the
//! nightly's three legs and in Node on `wasm32-unknown-unknown`:
//!
//! ```text
//! cargo test --target wasm32-unknown-unknown -p curvyo-document-core --test loro_bytes_golden
//! ```
//!
//! Loro (1.21.3 and 1.21.4) writes several tables in hash order and `lz4_flex` hashes five bytes on a 64-bit target;
//! the `curvyo/loro` fork fixes both. A Loro bump or a lost fork patch that reorders a writer fails here.
//! `CURVYO_UPDATE_GOLDEN=1` rewrites the list natively; the diff is read line by line.

#![allow(
    clippy::unwrap_used,
    clippy::pedantic,
    clippy::cast_possible_truncation,
    clippy::many_single_char_names,
    clippy::too_many_lines,
    missing_docs
)]

use std::collections::HashMap;
use std::fmt::Write as _;

use loro::{
    ExpandType, ExportMode, Frontiers, IdSpan, LoroDoc, LoroList, LoroMap, LoroValue, StyleConfig,
    StyleConfigMap, TreeID, TreeParentId, VersionVector,
};
use sha2::{Digest, Sha256};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

const GOLDEN: &str = include_str!("fixtures/loro_bytes/hashes.txt");

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn val(r: &mut Rng, depth: u32) -> LoroValue {
    match r.below(if depth > 2 { 5 } else { 7 }) {
        0 => LoroValue::Null,
        1 => LoroValue::Bool(r.below(2) == 0),
        2 => LoroValue::I64(r.below(100000) as i64 - 50000),
        3 => LoroValue::Double(r.below(1000) as f64 / 8.0),
        4 => LoroValue::from(format!("s{}", r.below(1000))),
        5 => LoroValue::from(
            (0..r.below(5))
                .map(|_| val(r, depth + 1))
                .collect::<Vec<_>>(),
        ),
        _ => {
            let mut m: HashMap<String, LoroValue> = HashMap::new();
            for _ in 0..r.below(40) {
                let k = format!("k{}", r.below(300));
                m.insert(k, val(r, depth + 1));
            }
            LoroValue::from(m)
        }
    }
}

fn edit(doc: &LoroDoc, r: &mut Rng, rounds: u32, nodes: &mut Vec<TreeID>) {
    let m = doc.get_map("root");
    let l = doc.get_list("list");
    let ml = doc.get_movable_list("ml");
    let t = doc.get_text("text");
    let tr = doc.get_tree("tree");
    for _ in 0..rounds {
        match r.below(9) {
            0 | 1 => {
                m.insert(&format!("key{}", r.below(200)), val(r, 0))
                    .unwrap();
            }
            2 => {
                let sub = m
                    .insert_container(&format!("sub{}", r.below(20)), LoroMap::new())
                    .unwrap();
                for _ in 0..r.below(30) {
                    sub.insert(&format!("x{}", r.below(100)), val(r, 1))
                        .unwrap();
                }
                if r.below(2) == 0 {
                    let sl = sub.insert_container("l", LoroList::new()).unwrap();
                    sl.push(val(r, 1)).unwrap();
                }
            }
            3 => {
                let n = l.len();
                l.insert(r.below(n as u64 + 1) as usize, val(r, 0)).unwrap();
            }
            4 => {
                ml.push(val(r, 0)).unwrap();
                if ml.len() > 3 && r.below(2) == 0 {
                    ml.mov(0, ml.len() - 1).unwrap();
                    ml.set(1, val(r, 0)).unwrap();
                }
            }
            5 => {
                let n = t.len_unicode();
                t.insert(
                    r.below(n as u64 + 1) as usize,
                    &format!("ab{} ", r.below(100)),
                )
                .unwrap();
                if t.len_unicode() > 8 {
                    t.mark(1..6, "bold", true).unwrap();
                    t.mark(2..4, "link", LoroValue::from(format!("u{}", r.below(9))))
                        .unwrap();
                }
            }
            6 => {
                let id = if nodes.is_empty() || r.below(3) == 0 {
                    tr.create(TreeParentId::Root).unwrap()
                } else {
                    tr.create(nodes[r.below(nodes.len() as u64) as usize])
                        .unwrap()
                };
                nodes.push(id);
                let meta = tr.get_meta(id).unwrap();
                for _ in 0..r.below(12) {
                    meta.insert(&format!("m{}", r.below(60)), val(r, 1))
                        .unwrap();
                }
            }
            7 => {
                m.delete(&format!("key{}", r.below(200))).unwrap();
            }
            _ => {
                doc.commit();
            }
        }
    }
    doc.commit();
}

fn big(doc: &LoroDoc, r: &mut Rng) {
    let t = doc.get_text("bigtext");
    let words = ["alpha ", "beta ", "gamma ", "delta ", "epsilon ", "zeta "];
    let mut text = String::new();
    while text.len() < 300_000 {
        text.push_str(words[r.below(6) as usize]);
    }
    t.insert(0, &text).unwrap();
    let l = doc.get_list("biglist");
    for i in 0..20_000u64 {
        l.push(LoroValue::from(format!("item-{}-{}", i % 97, r.below(50))))
            .unwrap();
    }
    let m = doc.get_map("bigmap");
    for i in 0..4_000u64 {
        m.insert(
            &format!("key{:05}", (i * 7919) % 10007),
            LoroValue::from(format!("value {}", r.below(40))),
        )
        .unwrap();
    }
    // Values over 64 KB (an LZ4 block over that size is where wasm32 and 64-bit used to differ): a
    // string, a binary and a map value that holds both.
    let blob: String = (0..110_000u64)
        .map(|i| words[((i * i / 7 + i / 13) % 6) as usize].as_bytes()[(i % 5) as usize] as char)
        .collect();
    let bin: Vec<u8> = (0..90_000u32)
        .map(|i| (i.wrapping_mul(2654435761) >> 13) as u8 % 61)
        .collect();
    let mut entry: HashMap<String, LoroValue> = HashMap::new();
    entry.insert("text".into(), LoroValue::from(blob.clone()));
    entry.insert("bytes".into(), LoroValue::from(bin.clone()));
    for k in 0..40 {
        entry.insert(format!("k{k}"), LoroValue::from(k as i64));
    }
    m.insert("blob", LoroValue::from(blob)).unwrap();
    m.insert("bin", LoroValue::from(bin)).unwrap();
    m.insert("entry", LoroValue::from(entry)).unwrap();
    doc.commit();
}

/// One output: its name, SHA-256 and length.
fn put(lines: &mut Vec<String>, name: &str, bytes: &[u8]) {
    let digest = Sha256::digest(bytes);
    let hex = digest.iter().fold(String::new(), |mut s, b| {
        write!(s, "{b:02x}").unwrap();
        s
    });
    lines.push(format!("{name} {hex} {}", bytes.len()));
}

fn dump(out: &mut Vec<String>, tag: &str, doc: &LoroDoc) {
    let f = doc.state_frontiers();
    let vv = doc.oplog_vv();
    put(
        out,
        &format!("{tag}.snapshot"),
        &doc.export(ExportMode::Snapshot).unwrap(),
    );
    put(
        out,
        &format!("{tag}.updates_all"),
        &doc.export(ExportMode::all_updates()).unwrap(),
    );
    put(
        out,
        &format!("{tag}.state_only"),
        &doc.export(ExportMode::state_only(Some(&f))).unwrap(),
    );
    put(out, &format!("{tag}.vv"), &vv.encode());
    put(out, &format!("{tag}.frontiers"), &f.encode());
    let mut half = VersionVector::default();
    for (p, c) in vv.iter() {
        half.insert(*p, c / 2);
    }
    put(
        out,
        &format!("{tag}.updates_from_half"),
        &doc.export(ExportMode::updates(&half)).unwrap(),
    );
    if let Ok(b) = doc.export(ExportMode::shallow_snapshot(&f)) {
        put(out, &format!("{tag}.shallow_f"), &b);
    }
    let json = doc
        .export_json_updates(&VersionVector::default(), &vv)
        .unwrap();
    put(
        out,
        &format!("{tag}.json_updates"),
        serde_json::to_string(&json).unwrap().as_bytes(),
    );
    let json2 = doc
        .export_json_updates_without_peer_compression(&VersionVector::default(), &vv)
        .unwrap();
    put(
        out,
        &format!("{tag}.json_updates_nopc"),
        serde_json::to_string(&json2).unwrap().as_bytes(),
    );
}

fn run() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut styles = StyleConfigMap::new();
    styles.insert(
        "bold".into(),
        StyleConfig {
            expand: ExpandType::After,
        },
    );
    styles.insert(
        "link".into(),
        StyleConfig {
            expand: ExpandType::None,
        },
    );
    let mut docs = vec![];
    for i in 0..12u64 {
        let d = LoroDoc::new();
        d.set_peer_id(1000 + i * 7919).unwrap();
        d.config_text_style(styles.clone());
        docs.push(d);
    }
    let mut r = Rng(42);
    let mut mids: Vec<Frontiers> = vec![];
    let mut nodes: Vec<Vec<TreeID>> = vec![vec![]; docs.len()];
    for round in 0..3 {
        for (d, n) in docs.iter().zip(nodes.iter_mut()) {
            edit(d, &mut r, 40, n);
        }
        // sync everything into everything (fixed order)
        for i in 0..docs.len() {
            for j in 0..docs.len() {
                if i != j {
                    let b = docs[j].export(ExportMode::all_updates()).unwrap();
                    docs[i].import(&b).unwrap();
                }
            }
        }
        let _ = round;
        mids.push(docs[0].oplog_frontiers());
    }
    big(&docs[3], &mut r);
    for i in 0..docs.len() {
        if i != 3 {
            let b = docs[3].export(ExportMode::all_updates()).unwrap();
            docs[i].import(&b).unwrap();
        }
    }
    let d0 = &docs[0];
    d0.commit();
    dump(&mut out, "d0", d0);
    // a second session on a reloaded doc: cold paths
    let snap = d0.export(ExportMode::Snapshot).unwrap();
    let re = LoroDoc::from_snapshot(&snap).unwrap();
    re.config_text_style(styles.clone());
    re.set_peer_id(777).unwrap();
    dump(&mut out, "reload_noedit", &re);
    let mut r2 = Rng(7);
    edit(&re, &mut r2, 15, &mut vec![]);
    dump(&mut out, "reload_edit", &re);
    // shallow import then edit
    if let Ok(sh) = d0.export(ExportMode::shallow_snapshot(&d0.state_frontiers())) {
        let sd = LoroDoc::new();
        sd.import(&sh).unwrap();
        sd.set_peer_id(888).unwrap();
        sd.config_text_style(styles.clone());
        edit(&sd, &mut r2, 10, &mut vec![]);
        dump(&mut out, "shallow_edit", &sd);
    }
    // fork + snapshot_at
    let mid = d0.oplog_frontiers();
    for (i, f) in mids.iter().enumerate() {
        if let Ok(b) = d0.export(ExportMode::snapshot_at(f)) {
            put(&mut out, &format!("snapshot_at_{i}"), &b);
        }
        if let Ok(b) = d0.export(ExportMode::shallow_snapshot(f)) {
            put(&mut out, &format!("shallow_at_{i}"), &b);
        }
        if let Ok(b) = d0.export(ExportMode::state_only(Some(f))) {
            put(&mut out, &format!("state_only_at_{i}"), &b);
        }
        let sub = LoroDoc::new();
        if let Ok(b) = d0.export(ExportMode::shallow_snapshot(f)) {
            sub.import(&b).unwrap();
            sub.set_peer_id(4242 + i as u64).unwrap();
            sub.config_text_style(styles.clone());
            edit(&sub, &mut r2, 12, &mut vec![]);
            dump(&mut out, &format!("shallow_at_{i}_edit"), &sub);
        }
    }
    let spans: Vec<_> = d0
        .oplog_vv()
        .iter()
        .map(|(p, c)| IdSpan::new(*p, c / 3, *c))
        .collect();
    let mut spans = spans;
    spans.sort_by_key(|s| s.peer);
    if let Ok(b) = d0.export(ExportMode::updates_in_range(spans.clone())) {
        put(&mut out, "updates_in_range", &b);
    }
    let jr = d0.export_json_in_id_span(spans[0]);
    put(
        &mut out,
        "json_in_span",
        serde_json::to_string(&jr).unwrap().as_bytes(),
    );
    let fk = d0.fork_at(&mids[0]).unwrap();
    dump(&mut out, "fork_at0", &fk);
    if let Ok(b) = d0.export(ExportMode::snapshot_at(&mid)) {
        put(&mut out, "snapshot_at", &b);
    }
    out.sort();
    out
}

#[test]
fn the_scripted_history_exports_the_committed_bytes() {
    let now = run().join("\n") + "\n";
    #[cfg(not(target_arch = "wasm32"))]
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/loro_bytes/hashes.txt");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &now).unwrap();
        return;
    }
    assert_eq!(now.lines().count(), GOLDEN.lines().count(), "{now}");
    for (got, want) in now.lines().zip(GOLDEN.lines()) {
        assert_eq!(got, want, "an export moved (name, SHA-256, length)");
    }
}
