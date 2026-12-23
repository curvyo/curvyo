//! "Not in sync" (`specs/yccg-cloud` ux-notes 20.8): a document whose received change keeps
//! failing for 60 s on the host's clock (the test net's virtual clock, never wall time) reads
//! "Not in sync", leaves "Syncing n of m", the header never says "Synced" meanwhile, and Download
//! again reads its stream again and starts the 60 s anew.

use super::Session;
use super::align_test_support::draw_rect;
use super::device_facts::OwnState;
use super::workspace_channel::{BackgroundItem, BackgroundKind};
use super::workspace_stuck::STUCK_AFTER_MS;
use super::workspace_sync_tests::{LID, joined, open_document};

/// B holds Lid open with a received change it cannot apply (it builds on one B never gets).
fn stuck_open() -> (super::sync_test_support::Net, usize) {
    let (mut net, a, b, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    open_document(&mut net, b, 0xb3, &written[0].1);
    net.run(2_500);
    let mut maker = Session::open(0xa9, &written[0].1).unwrap();
    draw_rect(&mut maker, (80.0, 10.0), (90.0, 20.0));
    let after_x = maker.document.version();
    draw_rect(&mut maker, (50.0, 50.0), (70.0, 70.0));
    let y = maker.document.export_updates(&after_x).unwrap();
    let channel = net.s(b).workspace_channel_mut().unwrap();
    channel.unsaved.push(BackgroundItem {
        seq: 900,
        document: LID,
        kind: BackgroundKind::Update,
        bytes: y,
    });
    channel.unapplied.insert((900, false));
    super::workspace_state_tests::sweep_all(&mut net, b);
    (net, b)
}

fn view(net: &mut super::sync_test_support::Net, b: usize) -> serde_json::Value {
    serde_json::from_str(&net.s(b).share_view_json()).unwrap()
}

#[test]
fn a_change_failing_for_60_s_reads_not_in_sync_and_never_synced() {
    let (mut net, b) = stuck_open();
    net.run(STUCK_AFTER_MS - 5_000);
    assert!(net.s(b).workspace_stuck().is_empty(), "not before 60 s");
    assert!(matches!(
        net.s(b).own_state(false),
        OwnState::Syncing { .. }
    ));
    net.run(6_000);
    // The host writes what the room sent again into the closed document's file.
    super::workspace_state_tests::sweep_all(&mut net, b);
    assert_eq!(
        net.s(b).workspace_stuck().into_iter().collect::<Vec<_>>(),
        vec![LID]
    );
    assert_eq!(
        net.s(b).workspace_stuck_paths(),
        vec![vec!["Lid.curvyo".to_owned()]]
    );
    assert_eq!(net.s(b).own_state(false), OwnState::NotInSync);
    assert!(
        !net.s(b).workspace_settled(),
        "never Synced while one is stuck"
    );
    let shown = view(&mut net, b);
    assert_eq!(shown["workspace"]["settled"], false);
    assert_eq!(shown["workspace"]["syncingLine"], "Not in sync");
    // Offline ranks above it (the header's order).
    net.set_link(b, false);
    net.run(6_000);
    assert!(matches!(
        net.s(b).own_state(false),
        OwnState::Offline { .. }
    ));
}

#[test]
fn download_again_reads_the_stream_again_and_starts_the_60_s_anew() {
    let (mut net, b) = stuck_open();
    net.run(STUCK_AFTER_MS + 1_000);
    assert!(!net.s(b).workspace_stuck().is_empty());
    net.s(b).workspace_get_again(LID);
    assert!(
        net.s(b).workspace_stuck().is_empty(),
        "the row leaves Not in sync at once"
    );
    net.pump();
    net.run(1_000);
    assert!(
        net.s(b).sync_online(),
        "the link is back after reading again"
    );
    // The change still does not apply: the state returns after the next 60 s.
    net.run(STUCK_AFTER_MS);
    super::workspace_state_tests::sweep_all(&mut net, b);
    assert_eq!(net.s(b).own_state(false), OwnState::NotInSync);
}

/// A background write that keeps failing makes its document stuck too; a write clears it.
#[test]
fn a_background_write_failing_for_60_s_is_stuck_until_written() {
    let (mut net, a, b, _written) = joined();
    let _ = a;
    let channel = net.s(b).workspace_channel_mut().unwrap();
    channel.handed.insert(
        LID,
        vec![BackgroundItem {
            seq: 5,
            document: LID,
            kind: BackgroundKind::Update,
            bytes: Vec::new(),
        }],
    );
    net.s(b).background_write_failed(LID);
    net.run(STUCK_AFTER_MS + 1_000);
    assert!(net.s(b).workspace_stuck().contains(&LID));
    net.s(b).background_written(LID, 5);
    net.run(100);
    assert!(net.s(b).workspace_stuck().is_empty());
}
