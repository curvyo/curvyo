# Adding to the project file: features, not a version number

ADR [dqvc](../adr/dqvc-project-file-features-instead-of-a-version-per-change.md). `format_version` is frozen
(110) and is not raised for a story any more; content that older builds do not know is a **feature** in
`curvyo-document-core/src/features.rs` (`REGISTRY`).

## Adding a feature

1. Choose the **level** by what an older build would do wrong with the data:
   - `Optional` when it can ignore the data and everything it draws, cuts and burns stays right. Build the
     data so that this is true: next to a value that depends on older data, store a **fingerprint of that
     data** (the RGB a thread link was made for) and use the value only while the fingerprint still matches.
   - `Readonly` when an older build could show the file but would damage it by editing (a new operation kind
     it would skip). The older build opens it, saving is off.
   - `Required` when an older build would draw, cut or burn wrongly and cannot show it safely. It refuses.
2. Add a `Feature { name: "<area>.<thing>", v: 1, level, since: "<release>", used: fn(&Document) -> bool }`.
   `used` is true only when the document really holds the content, so a file without it lists nothing and
   stays readable by every build.
3. Write the keys only when they differ from the default a missing key reads as. Never change what an existing
   key means: that is a new feature (or a new key).
4. A golden named by the feature, `tests/fixtures/<area>_<thing>_v1.curvyo`, and a test that an older reading
   (the key removed) opens it.
5. A change of the feature's own format raises its `v` (with a migration from the earlier `v` and a golden);
   a higher `v` than a build knows is handled by the feature's level.

## At a release

Copy the registry's `name: v` pairs into `curvyo-document-core/features.released.json`. The test
`the_registry_keeps_every_released_feature` then keeps them. The cut of the preview files (raise the oldest
readable `format_version`, delete the migrations below it) is its own change at that moment.

## What older builds keep without being asked

Unknown Loro keys, unknown manifest fields, unknown feature entries and unknown zip members are written back
as they were (`container_passthrough.rs`). A name is derived (rebuilt on save) only when it is listed in
`OWN_MEMBERS` there.
