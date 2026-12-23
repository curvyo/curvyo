//! `specs/yccg-cloud` c3 on the session: binding a cloud document is its Recent opening, once,
//! named by the list (criterion 49 a, ux-notes 21.4 answer A3).

use super::workspace_recent::RecentOpening;
use super::workspace_sync_tests::{LEFT, LID, WORKSPACE, joined, open_document};

/// Opening a document of the workspace makes one opening with its list path, taken once;
/// another document is another opening.
#[test]
fn binding_a_cloud_document_is_its_opening_once() {
    let (mut net, _a, b, written) = joined();
    open_document(&mut net, b, 0xb3, &written[0].1);
    let opening = net.s(b).take_recent_opening().expect("an opening");
    assert_eq!(
        opening,
        RecentOpening {
            workspace: WORKSPACE,
            document: LID,
            path: vec!["Lid".to_owned()],
            at: opening.at,
        }
    );
    assert_eq!(net.s(b).take_recent_opening(), None, "taken once");
    // The link handed away and back binds the document again: an opening again, which the
    // devices list writes only when it is not the newest entry or a minute has passed
    // (`DevicesList::record_opening`).
    let link = net.s(b).take_workspace_link().expect("a link");
    net.s(b).attach_workspace_link(link);
    assert_eq!(
        net.s(b).take_recent_opening().map(|o| o.document),
        Some(LID)
    );
    open_document(&mut net, b, 0xb4, &written[1].1);
    let opening = net.s(b).take_recent_opening().expect("the other document");
    assert_eq!(opening.document, LEFT);
    assert_eq!(opening.path, vec!["Sides".to_owned(), "Left".to_owned()]);
}

/// The held list's paths name the rows.
#[test]
fn the_held_list_gives_every_documents_path() {
    let (mut net, _a, b, written) = joined();
    open_document(&mut net, b, 0xb3, &written[0].1);
    let (workspace, paths) = net.s(b).workspace_recent_paths().expect("a held list");
    assert_eq!(workspace, WORKSPACE);
    assert!(paths.contains(&(LID, vec!["Lid".to_owned()])));
    assert!(paths.contains(&(LEFT, vec!["Sides".to_owned(), "Left".to_owned()])));
}

/// UX review of c2/c3, M3: openings quicker than the host's look (about 1 s) are each an
/// opening, oldest first, each with the time of its binding; none replaces another.
#[test]
fn quick_successive_openings_are_each_kept_in_order() {
    let (mut net, _a, b, written) = joined();
    open_document(&mut net, b, 0xb3, &written[0].1);
    net.run(400);
    open_document(&mut net, b, 0xb4, &written[1].1);
    let first = net.s(b).take_recent_opening().expect("the first opening");
    let second = net.s(b).take_recent_opening().expect("the second opening");
    assert_eq!((first.document, second.document), (LID, LEFT));
    assert!(first.at < second.at, "{:?} {:?}", first.at, second.at);
    assert_eq!(net.s(b).take_recent_opening(), None);
}
