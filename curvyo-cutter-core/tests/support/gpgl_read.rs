//! A test-only GPGL reader (`specs/0159-cutting-plotter` criterion 71, `adrs.md` PL26): reads a
//! file of `write_gpgl` back into its operations, each with its tool, speed level, force, knife
//! compensation and pieces in micrometres from the page's top-left corner.

use curvyo_geometry_core::PointUm;

/// One operation as read: from one tool select to the next.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ReadOperation {
    /// The tool `J` selects.
    pub tool: u8,
    /// The speed level of `!`.
    pub speed: u8,
    /// The force of `FX`.
    pub force: u16,
    /// Whether `FC0` switches the machine's knife compensation off.
    pub compensation_off: bool,
    /// The tool-down pieces: each a move and its draws, in µm.
    pub pieces: Vec<Vec<PointUm>>,
}

/// The operations `text` holds, with plotter steps of `step_um`; panics on a command it does not
/// know, so a writer change shows here.
pub fn read_gpgl(text: &str, step_um: i64) -> Vec<ReadOperation> {
    let mut ops: Vec<ReadOperation> = Vec::new();
    let numbers =
        |args: &str| -> Vec<i64> { args.split(',').map(|n| n.parse().unwrap()).collect() };
    let point = |feed: i64, carriage: i64| PointUm::new(carriage * step_um, feed * step_um);
    let commands: Vec<&str> = text.split('\u{3}').collect();
    assert_eq!(commands.last(), Some(&""), "every command ends in ETX");
    for command in &commands[..commands.len() - 1] {
        if command.starts_with("FN") || command.starts_with('\\') || command.starts_with('Z') {
            continue;
        }
        if let Some(args) = command.strip_prefix("FX") {
            let n = numbers(args);
            let op = ops.last_mut().unwrap();
            assert_eq!(n[1], i64::from(op.tool));
            op.force = u16::try_from(n[0]).unwrap();
        } else if let Some(args) = command.strip_prefix("FC") {
            let n = numbers(args);
            let op = ops.last_mut().unwrap();
            assert_eq!((n[0], n[2]), (0, i64::from(op.tool)));
            op.compensation_off = true;
        } else if let Some(args) = command.strip_prefix('!') {
            let n = numbers(args);
            let op = ops.last_mut().unwrap();
            assert_eq!(n[1], i64::from(op.tool));
            op.speed = u8::try_from(n[0]).unwrap();
        } else if let Some(args) = command.strip_prefix('J') {
            ops.push(ReadOperation {
                tool: args.parse().unwrap(),
                ..ReadOperation::default()
            });
        } else if let Some(args) = command.strip_prefix('M') {
            let n = numbers(args);
            if let Some(op) = ops.last_mut() {
                op.pieces.push(vec![point(n[0], n[1])]);
            }
        } else if let Some(args) = command.strip_prefix('D') {
            let n = numbers(args);
            let piece = ops.last_mut().unwrap().pieces.last_mut().unwrap();
            piece.extend(n.chunks(2).map(|p| point(p[0], p[1])));
        } else {
            panic!("unknown command {command:?}");
        }
    }
    // The closing move home is no piece.
    for op in &mut ops {
        op.pieces.retain(|piece| piece.len() > 1);
    }
    ops
}
