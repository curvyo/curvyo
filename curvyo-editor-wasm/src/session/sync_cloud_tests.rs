//! A shared workspace on a cloud that requires a login (`specs/yccg-cloud` b2): what the Share
//! tab's view says when the relay refuses the link, with every file and the document untouched.

use std::collections::BTreeSet;

use curvyo_sync_core::{Gate, Login, Millis, Relay};
use curvyo_ui_core::cloud_access_text::Who;

use super::Session;
use super::align_test_support::draw_rect;
use super::sync_test_support::{DOC, Net, ROOM, SERVER, seeds, view};

/// A device that shares a workspace on a relay that requires a login from `grace_end` on.
fn refused_share(who: Who, group: Option<[u8; 16]>) -> (Net, usize) {
    let mut net = Net::new();
    net.relay = Relay::new().with_gate(Gate {
        login: Login::Required {
            grace_end: Millis(0),
        },
        enabled: BTreeSet::new(),
        ..Gate::default()
    });
    let mut session = Session::new(1);
    draw_rect(&mut session, (0.0, 0.0), (10.0, 10.0));
    let bytes = curvyo_document_core::pack(&session.document, "test").unwrap();
    let mut builder = crate::WorkspaceShareBuilder::new(ROOM, 0xa1, 1_800_000_000, [4; 16]);
    builder
        .add_document(&["Poster.curvyo".to_owned()], &bytes, DOC)
        .unwrap();
    let (prepared, _files) = builder.finish([6; 16]);
    let a = net.add(session);
    let now = net.now;
    net.s(a)
        .share_workspace(SERVER, "Anna", "Box job", prepared, &seeds(1, 0), now)
        .unwrap();
    net.s(a).sync_prepare(group, who, None, None);
    net.pump();
    net.run(200);
    (net, a)
}

#[test]
fn a_refused_share_says_login_required_in_every_short_slot() {
    let (net, a) = refused_share(Who::Browser, None);
    let shown = view(&net.devices[a].session);
    assert_eq!(net.devices[a].session.cloud_access_kind(), "login-required");
    assert_eq!(shown["access"]["kind"], "login-required");
    assert_eq!(shown["access"]["word"], "Login required");
    assert_eq!(shown["stateLine"], "Login required");
    assert_eq!(shown["pillText"], "Login required");
    assert_eq!(shown["workspace"]["headerLine"], "Login required");
    assert_eq!(
        shown["access"]["line"],
        "This cloud requires a login. Sign in to keep syncing Box job. Your work stays on this device."
    );
    assert_eq!(shown["ended"], "refused");
}

#[test]
fn a_desktop_is_not_told_to_sign_in_to_a_workspace() {
    let (net, a) = refused_share(Who::Desktop, Some([0x6e; 16]));
    let shown = view(&net.devices[a].session);
    assert_eq!(
        shown["access"]["line"],
        "This cloud requires a login to keep syncing Box job. Your work stays on this device."
    );
}

#[test]
fn a_browser_whose_session_ended_reads_sign_in_again() {
    let (net, a) = refused_share(Who::SessionEnded, None);
    let shown = view(&net.devices[a].session);
    assert_eq!(shown["workspace"]["headerLine"], "Sign in again");
    assert_eq!(shown["access"]["signInAgain"], true);
}

#[test]
fn the_document_stays_editable_after_a_refusal() {
    let (mut net, a) = refused_share(Who::Browser, None);
    draw_rect(net.s(a), (20.0, 0.0), (30.0, 10.0));
    net.run(200);
    assert!(net.json(a).len() > 2, "the local document is still there");
}

#[test]
fn a_link_without_a_refusal_has_no_access_state() {
    let mut net = Net::new();
    let a = net.add(Session::new(1));
    assert_eq!(net.s(a).cloud_access_kind(), "");
    net.s(a).sync_prepare(None, Who::Desktop, None, None);
    assert!(view(&net.devices[a].session)["access"].is_null());
}
