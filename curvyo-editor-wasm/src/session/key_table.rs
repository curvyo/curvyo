//! The key table and its gate (`specs/0010-edit-interaction-polish/` criteria 54, 55, 60, 61;
//! `specs/0023-groups` criterion 7): a pure function from one key event and the facts of the
//! session to the action the session takes. The session's keyboard that carries the actions out
//! is in `keys.rs`.

use curvyo_document_core::Direction;
use curvyo_ui_core::{Arrow, EntryKey, FlipAxis, Reorder};

use super::Tool;
use super::keys::{KeyHint, KeyInput};

/// How many objects the Select tool has selected, as far as the key table
/// cares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Selected {
    None,
    One,
    Many,
}

/// Everything about the session the key table reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)] // one flag per session fact the table reads
pub(super) struct KeyState {
    pub(super) tool: Tool,
    /// A drag is in flight in the active tool, or the canvas is panned.
    pub(super) operation_in_flight: bool,
    /// The Pen has an unfinished path.
    pub(super) pen_open: bool,
    /// The Pen's path in progress has a last node and the Pen entry chip is closed: Tab opens it
    /// (`specs/0072-pen-angle-snap-and-typed-values` criterion 12).
    pub(super) pen_entry_ready: bool,
    /// The Pen entry chip is open: a stray Enter on the canvas does not finish the path
    /// (`0072` criterion 19).
    pub(super) pen_entry_open: bool,
    /// A pointer button is held: Tab is consumed and opens nothing (`0072` criterion 14).
    pub(super) button_held: bool,
    /// An entry chip is open.
    pub(super) entry_open: bool,
    pub(super) selected: Selected,
    /// The Offset tool has a closed operand selected and no drag: O and Enter open its chip
    /// (`specs/0038-path-offset` criteria 25, 53).
    pub(super) offset_ready: bool,
    /// A corner drag of the Offset tool is in flight: Alt steps its corner style
    /// (`specs/0038-path-offset` criterion 13).
    pub(super) offset_dragging: bool,
    /// The Node tool has at least one node selected (`0172` criterion 10); a selected segment or
    /// handle alone does not count.
    pub(super) nodes_selected: bool,
    /// An operation bar's preview is held (`path_preview_held`): keys that write the document are
    /// consumed with no effect (`0172` criterion 98, ADR note N21).
    pub(super) preview_open: bool,
    /// The Node tool's editing set has a path with a node: Tab walks (`0172` criterion 83).
    pub(super) node_editing: bool,
    /// The canvas text editor has the caret: Ctrl+C and Ctrl+V are the text's, Ctrl+D is consumed
    /// (`0175` criterion 40, UX notes U5).
    pub(super) text_editing: bool,
    /// This laser page's frame runs (`Session::set_frame_running`): Alt+Arrow nudges
    /// (`0140` criteria 5 and 6).
    pub(super) frame_running: bool,
}

/// What the key table decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum KeyAction {
    Ignore,
    SetTool(Tool),
    OpenEntry(EntryKey),
    Delete,
    FinishPen,
    Escape,
    Hint(KeyHint),
    History(Direction),
    ObjectHistory(Direction),
    SelectAll,
    Nudge(Arrow),
    /// Alt+Arrow (1 mm) or Ctrl+Alt+Arrow (`fine`, 0.1 mm) while this page's frame runs (`0140`
    /// criterion 5).
    FrameNudge {
        arrow: Arrow,
        fine: bool,
    },
    /// An arrow in the Node tool with nodes selected: they move (`0172` criteria 10 to 14).
    NudgeNodes(Arrow),
    /// Ctrl+Delete or Ctrl+Backspace (Cmd+Backspace) in the Node tool with nodes selected: Delete,
    /// keep shape (`0172` criterion 86).
    DeleteKeepShape,
    /// Tab or Shift+Tab in the Node tool: select the next or previous node (`0172` criterion 83).
    StepNode {
        /// Tab goes forward, Shift+Tab back.
        forward: bool,
    },
    /// Enter in the Node tool with nodes selected: the focus goes to the X field (`0172`
    /// criterion 84).
    FocusPosition,
    Group,
    Ungroup,
    EnterGroup,
    Reorder(Reorder),
    OpenOffsetChip,
    StepOffsetCornerStyle,
    /// H or V in the Select tool with a selection (`specs/0056-mirror-and-negative-scale/`
    /// criterion 4, Proposal).
    Flip(FlipAxis),
    StartPlacement,
    /// Enter in the Generators tool places the chosen kind (`specs/0141` UX notes §13).
    PlaceGenerated,
    /// Tab in the Pen with a last node (`0072` criterion 12).
    OpenPenEntry,
    /// The key is taken from the page and does nothing (`0072` criterion 14).
    Consume,
    /// Alt in the Measure tool: switches Radius and Diameter while a radius is placed (`0070`
    /// criterion 6).
    MeasureAlt,
    /// Enter in the Measure tool: places the selection's dimension (`0070` criterion 5).
    MeasureEnter,
    /// Ctrl+C: copies the selected objects, or the selected nodes in the Node tool (`0175`
    /// criteria 2, 14, 29).
    Copy,
    /// Ctrl+V, or Ctrl+Shift+V with `as_new`: pastes the held copy (`0175` criteria 3, 34).
    Paste {
        /// Ctrl+Shift+V: held nodes become a new object.
        as_new: bool,
    },
    /// Ctrl+D: duplicates the selected objects in place (`0175` criterion 4).
    Duplicate,
}

impl KeyAction {
    /// Whether the action writes the document: consumed with no effect while an operation bar's
    /// preview is open (`0172` criterion 98). Undo and Redo are not here: they close the preview
    /// in `history_key`. Copy is not here: it changes nothing (`0175` criterion 37).
    pub(super) fn writes_document(self) -> bool {
        matches!(
            self,
            Self::Delete
                | Self::DeleteKeepShape
                | Self::NudgeNodes(_)
                | Self::Nudge(_)
                | Self::FrameNudge { .. }
                | Self::Paste { .. }
                | Self::Duplicate
        )
    }
}

/// Ctrl+C, Ctrl+V, Ctrl+Shift+V and Ctrl+D (`0175` criteria 11, 12, 37, 40, ADR note E1), matched
/// on the typed character so a German layout works. `None` for every other key. Alt, Shift (but
/// on V), a text field, a typed entry or a drag in flight leave the key to the page; a held key
/// is consumed with no effect so one press acts once; the Pen with an unfinished path allows
/// Copy and refuses Paste and Duplicate with the Pen hint; the canvas text editor keeps C and V
/// and consumes D so the browser's bookmark dialog never opens over the text.
fn clipboard_action(input: &KeyInput<'_>, state: KeyState) -> Option<KeyAction> {
    if !input.ctrl {
        return None;
    }
    let letter = ["c", "v", "d"]
        .into_iter()
        .find(|l| input.key.eq_ignore_ascii_case(l))?;
    let shift_ok = letter == "v";
    if input.alt || (input.shift && !shift_ok) {
        return Some(KeyAction::Ignore);
    }
    if letter == "d" && state.text_editing && !state.entry_open {
        return Some(KeyAction::Consume);
    }
    if input.dom_blocked || state.text_editing || state.entry_open || state.operation_in_flight {
        return Some(KeyAction::Ignore);
    }
    if input.repeat {
        return Some(KeyAction::Consume);
    }
    Some(match letter {
        "c" => KeyAction::Copy,
        _ if state.pen_open => KeyAction::Hint(KeyHint::FinishPenFirst),
        "v" => KeyAction::Paste {
            as_new: input.shift,
        },
        _ => KeyAction::Duplicate,
    })
}

/// What Tab does: in the Pen with a path in progress it opens the entry chip or, with a button
/// held or as a repeat, is consumed so focus stays on the canvas (`0072` criteria 12, 14).
/// Elsewhere, and with Ctrl, Alt or Cmd, it is not handled.
fn tab_action(input: &KeyInput<'_>, state: KeyState) -> KeyAction {
    if state.tool == Tool::Node {
        return node_tab_action(input, state);
    }
    if state.tool != Tool::Pen || !state.pen_open || input.ctrl || input.alt || input.dom_blocked {
        return KeyAction::Ignore;
    }
    if state.pen_entry_ready && !state.button_held && !input.repeat {
        KeyAction::OpenPenEntry
    } else {
        KeyAction::Consume
    }
}

/// Tab in the Node tool (`0172` criterion 83, ADR note N12): it walks the nodes of the editing set
/// and is consumed while it does; a button held or a drag consumes it with no effect so the focus
/// never leaves mid-drag. Ctrl, Alt, a text field, a chip, an operation bar or nothing to walk
/// leave it to the page.
fn node_tab_action(input: &KeyInput<'_>, state: KeyState) -> KeyAction {
    if input.ctrl
        || input.alt
        || input.dom_blocked
        || state.entry_open
        || state.preview_open
        || !state.node_editing
    {
        return KeyAction::Ignore;
    }
    if state.button_held || state.operation_in_flight {
        return KeyAction::Consume;
    }
    KeyAction::StepNode {
        forward: !input.shift,
    }
}

/// Whether Enter may enter a group: the Select tool, a plain press, nothing in flight.
fn enter_acts(input: &KeyInput<'_>, state: KeyState) -> bool {
    matches!(state.tool, Tool::Select | Tool::Text)
        && !input.repeat
        && !input.dom_blocked
        && !input.ctrl
        && !input.alt
        && !input.shift
        && !state.operation_in_flight
        && !state.pen_open
        && !state.entry_open
}

/// The stacking-order keys (`specs/0050-layers-and-objects-panel` criterion 33): Home, End,
/// Page Up and Page Down act in the Select tool with a selection, plain presses, gated like every
/// letter. `None` for any other key.
fn reorder_action(input: &KeyInput<'_>, state: KeyState, gate_open: bool) -> Option<KeyAction> {
    let how = match input.key {
        "Home" => Reorder::Front,
        "End" => Reorder::Back,
        "PageUp" => Reorder::Forward,
        "PageDown" => Reorder::Backward,
        _ => return None,
    };
    let acts = gate_open
        && !input.ctrl
        && !input.alt
        && !input.shift
        && !input.repeat
        && state.tool == Tool::Select
        && state.selected != Selected::None;
    Some(if acts {
        KeyAction::Reorder(how)
    } else {
        KeyAction::Ignore
    })
}

/// What Enter does: finish the Pen path, open the Offset entry chip, or enter the one selected
/// group (the session says whether there is one).
fn enter_action(input: &KeyInput<'_>, state: KeyState) -> KeyAction {
    // With the Pen entry chip open a stray Enter on the canvas does not finish the path (`0072`
    // criterion 19); the chip's own Enter places.
    if state.tool == Tool::Node {
        let acts = state.nodes_selected
            && !input.repeat
            && !input.dom_blocked
            && !input.ctrl
            && !input.alt
            && !input.shift
            && !state.operation_in_flight
            && !state.entry_open
            && !state.preview_open;
        if acts {
            KeyAction::FocusPosition
        } else {
            KeyAction::Ignore
        }
    } else if state.tool == Tool::Pen && state.pen_entry_open {
        KeyAction::Ignore
    } else if state.tool == Tool::Pen && state.pen_open {
        KeyAction::FinishPen
    } else if state.tool == Tool::Measure && !input.repeat && !input.dom_blocked {
        KeyAction::MeasureEnter
    } else if offset_enter_acts(input, state) {
        KeyAction::OpenOffsetChip
    } else if placement_enter_acts(input, state) {
        if state.tool.is_generator() {
            KeyAction::PlaceGenerated
        } else {
            KeyAction::StartPlacement
        }
    } else if enter_acts(input, state) {
        KeyAction::EnterGroup
    } else {
        KeyAction::Ignore
    }
}

/// Whether Enter opens the Offset entry chip: the Offset tool with an operand, a plain press,
/// nothing in flight and no chip open.
fn offset_enter_acts(input: &KeyInput<'_>, state: KeyState) -> bool {
    state.tool == Tool::Offset
        && state.offset_ready
        && !input.repeat
        && !input.dom_blocked
        && !input.ctrl
        && !input.alt
        && !input.shift
        && !state.operation_in_flight
        && !state.entry_open
}

/// Whether Enter starts a click-to-create placement (`specs/0052-click-to-create-shapes`
/// criterion 26): a creation tool, a plain press, nothing in flight (a running placement
/// included) and no chip open.
fn placement_enter_acts(input: &KeyInput<'_>, state: KeyState) -> bool {
    matches!(
        state.tool,
        Tool::Rectangle | Tool::Ellipse | Tool::PolygonStar | Tool::Generators | Tool::QrCode
    ) && !input.repeat
        && !input.dom_blocked
        && !input.ctrl
        && !input.alt
        && !input.shift
        && !state.operation_in_flight
        && !state.entry_open
}

/// Whether the active tool selects objects: the Select tool and the Offset tool
/// (`specs/0038-path-offset` criterion 27) take Ctrl+A and the arrows.
fn selects(state: KeyState) -> bool {
    matches!(state.tool, Tool::Select | Tool::Offset)
}

/// Group and Ungroup (`0023` criterion 7): Ctrl+G and Shift+Ctrl+G, once per press, gated like
/// every shortcut. `None` for any other key.
fn group_action(input: &KeyInput<'_>, state: KeyState, gate_open: bool) -> Option<KeyAction> {
    if !(input.ctrl && input.key.eq_ignore_ascii_case("g")) {
        return None;
    }
    let acts = gate_open && !input.alt && !input.repeat && state.tool == Tool::Select;
    Some(match (acts, input.shift) {
        (true, false) => KeyAction::Group,
        (true, true) => KeyAction::Ungroup,
        (false, _) => KeyAction::Ignore,
    })
}

/// The key table and its gate (criteria 54, 55, 60, 61) as a pure function:
/// the one place that says what a key does in which state.
pub(super) fn decide(input: &KeyInput<'_>, state: KeyState) -> KeyAction {
    let action = decide_unguarded(input, state);
    if state.preview_open && action.writes_document() {
        KeyAction::Consume
    } else {
        action
    }
}

/// [`decide`] before the preview rule.
fn decide_unguarded(input: &KeyInput<'_>, state: KeyState) -> KeyAction {
    match input.key {
        // Never gated by the list of criterion 55; a held Escape acts once.
        "Escape" => {
            return if input.repeat {
                KeyAction::Ignore
            } else {
                KeyAction::Escape
            };
        }
        "Enter" => return enter_action(input, state),
        "Tab" => return tab_action(input, state),
        // Alt during an Offset corner drag steps its corner style; held Alt steps once
        // (`specs/0038-path-offset` criterion 13). Elsewhere Alt is not intercepted.
        "Alt" => {
            return if state.tool == Tool::Measure && !input.dom_blocked {
                KeyAction::MeasureAlt
            } else if state.offset_dragging && !input.repeat {
                KeyAction::StepOffsetCornerStyle
            } else {
                KeyAction::Ignore
            };
        }
        _ => {}
    }
    // The two keys of `specs/0044-editing-quick-wins/`: they pass the same gate as the letters
    // (no text field, drag, entry chip or unfinished Pen path), and are decided before the line
    // below, which would ignore every key with Ctrl.
    if let Some(action) = clipboard_action(input, state) {
        return action;
    }
    let gate_open =
        !input.dom_blocked && !state.operation_in_flight && !state.pen_open && !state.entry_open;
    if let Some(arrow) = Arrow::from_key(input.key) {
        // While this page's frame runs Alt (1 mm) and Ctrl+Alt (0.1 mm) nudge the selection; with
        // no frame running they are not ours and stay unprevented (`0140` criteria 5 and 6).
        if input.alt {
            let acts = state.frame_running
                && gate_open
                && !input.shift
                && selects(state)
                && state.selected != Selected::None;
            return if acts {
                KeyAction::FrameNudge {
                    arrow,
                    fine: input.ctrl,
                }
            } else {
                KeyAction::Ignore
            };
        }
        let plain = gate_open && !input.ctrl;
        // In the Node tool the arrow edits nodes and never moves objects (`0172` criterion 14).
        return if plain && state.tool == Tool::Node && state.nodes_selected {
            KeyAction::NudgeNodes(arrow)
        } else if plain && selects(state) && state.selected != Selected::None {
            KeyAction::Nudge(arrow)
        } else {
            KeyAction::Ignore
        };
    }
    if let Some(action) = reorder_action(input, state, gate_open) {
        return action;
    }
    if input.ctrl && input.key.eq_ignore_ascii_case("a") {
        // The Node tool selects every node of its editing set (`0053` criterion 22).
        let tool_acts = selects(state) || state.tool == Tool::Node;
        let acts = gate_open && !input.alt && !input.shift && !input.repeat && tool_acts;
        return if acts {
            KeyAction::SelectAll
        } else {
            KeyAction::Ignore
        };
    }
    if let Some(action) = group_action(input, state, gate_open) {
        return action;
    }
    // Letters are matched without regard to Caps Lock.
    let letter = match input.key.chars().collect::<Vec<_>>().as_slice() {
        [c] if c.is_ascii_alphabetic() => Some(c.to_ascii_lowercase()),
        _ => None,
    };
    if let Some(direction) = super::history::history_direction(input, letter) {
        return super::history::history_action(direction, input, state);
    }
    if let Some(direction) = super::object_history::object_history_direction(input, letter) {
        return super::object_history::object_history_action(direction, input, state);
    }
    // Ctrl+Delete and Ctrl+Backspace (Cmd+Backspace on macOS) delete the nodes and keep the
    // shape; it acts once per press and only in the Node tool with nodes selected.
    if input.ctrl && matches!(input.key, "Delete" | "Backspace") {
        let acts = gate_open
            && !input.alt
            && !input.shift
            && !input.repeat
            && state.tool == Tool::Node
            && state.nodes_selected;
        return if acts {
            KeyAction::DeleteKeepShape
        } else {
            KeyAction::Ignore
        };
    }
    if input.repeat || input.ctrl || input.alt || input.dom_blocked {
        return KeyAction::Ignore;
    }
    letter_action(input, state, letter)
}

/// The action of a plain letter, `*`, Delete or Backspace that passed the gate.
fn letter_action(input: &KeyInput<'_>, state: KeyState, letter: Option<char>) -> KeyAction {
    let binding = match (letter, input.key) {
        (Some('b'), _) => Binding::Tool(Tool::Pen),
        (Some('n'), _) => Binding::Tool(Tool::Node),
        (Some('e'), _) => Binding::Tool(Tool::Ellipse),
        (Some('o'), _) => Binding::Tool(Tool::Offset),
        (Some('t'), _) => Binding::Tool(Tool::Text),
        // The QR code tool (`specs/nnm2-qr-code-tool` criterion 1).
        (Some('q'), _) => Binding::Tool(Tool::QrCode),
        // The Pencil (`specs/0158-pen-display` slice 1, UX notes §1): a tool letter in every state.
        (Some('p'), _) => Binding::Tool(Tool::Pencil),
        // The Trace tool (`specs/0025-raster-trace` criterion 1); Ctrl+I stays Import.
        (Some('i'), _) => Binding::Tool(Tool::Trace),
        (_, "*") => Binding::Tool(Tool::PolygonStar),
        (Some('r'), _) => Binding::Entry(EntryKey::Angle, Tool::Rectangle),
        (Some('s'), _) => Binding::Entry(EntryKey::Size, Tool::Select),
        // M is the Measure tool, and the move entry in the Select tool with a selection
        // (`specs/0070-measure-and-dimension` criterion 2).
        (Some('m'), _) => Binding::Entry(EntryKey::Move, Tool::Measure),
        (Some('k'), _) => Binding::EntryOnly(if input.shift {
            EntryKey::SkewY
        } else {
            EntryKey::SkewX
        }),
        (Some('h'), _) => Binding::Flip(FlipAxis::Horizontal),
        (Some('v'), _) => Binding::Flip(FlipAxis::Vertical),
        (_, "Delete" | "Backspace") => Binding::Delete,
        _ => return KeyAction::Ignore,
    };
    // Shift is allowed only for `*` and Shift+K.
    if input.shift && input.key != "*" && letter != Some('k') {
        return KeyAction::Ignore;
    }
    if state.operation_in_flight || state.pen_open || state.entry_open {
        return KeyAction::Ignore;
    }
    match binding {
        // O in the Offset tool with an operand opens the chip; otherwise it is the tool letter.
        Binding::Tool(Tool::Offset) if state.tool == Tool::Offset && state.offset_ready => {
            KeyAction::OpenOffsetChip
        }
        Binding::Tool(tool) => KeyAction::SetTool(tool),
        Binding::Delete => KeyAction::Delete,
        // The one state that changes a letter: the Select tool with an
        // object selected acts on it; every other state switches tool.
        Binding::Entry(entry, tool) => match (state.tool, state.selected) {
            (Tool::Select, Selected::One | Selected::Many) => KeyAction::OpenEntry(entry),
            _ => KeyAction::SetTool(tool),
        },
        // M and K have no tool to fall back to: outside the Select tool, or
        // with nothing selected, they only explain themselves.
        Binding::EntryOnly(entry) => match (state.tool, state.selected) {
            (Tool::Select, Selected::One | Selected::Many) => KeyAction::OpenEntry(entry),
            _ => KeyAction::Hint(KeyHint::SelectFirst),
        },
        // H and V flip in the Select tool only; with nothing selected they explain
        // themselves as M and K do, and every other tool ignores them (`0056` criterion 4).
        Binding::Flip(axis) => match (state.tool, state.selected) {
            (Tool::Select, Selected::One | Selected::Many) => KeyAction::Flip(axis),
            (Tool::Select, Selected::None) => KeyAction::Hint(KeyHint::SelectFirst),
            _ => KeyAction::Ignore,
        },
    }
}

/// What a key that passed the gate is bound to.
#[derive(Debug, Clone, Copy)]
enum Binding {
    Tool(Tool),
    /// The typed entry in the Select tool with a selection, else the tool.
    Entry(EntryKey, Tool),
    /// The typed entry in the Select tool with a selection, else a hint.
    EntryOnly(EntryKey),
    /// A flip in the Select tool with a selection, else a hint (Select) or nothing.
    Flip(FlipAxis),
    Delete,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(tool: Tool) -> KeyState {
        KeyState {
            tool,
            operation_in_flight: false,
            pen_open: false,
            pen_entry_ready: false,
            pen_entry_open: false,
            button_held: false,
            entry_open: false,
            selected: Selected::One,
            offset_ready: false,
            offset_dragging: false,
            nodes_selected: false,
            preview_open: false,
            node_editing: false,
            text_editing: false,
            frame_running: false,
        }
    }

    fn chord(key: &str) -> KeyInput<'_> {
        KeyInput {
            key,
            ctrl: true,
            ..KeyInput::default()
        }
    }

    /// `0175` criterion 11: C, V, Shift+V and D act with Ctrl in every drawing tool, matched on the
    /// typed character (a German layout reports the same `key`), either case.
    #[test]
    fn the_three_chords_act_in_every_tool() {
        for tool in [
            Tool::Select,
            Tool::Node,
            Tool::Pen,
            Tool::Rectangle,
            Tool::Text,
        ] {
            let st = state(tool);
            for (key, want) in [
                ("c", KeyAction::Copy),
                ("C", KeyAction::Copy),
                ("v", KeyAction::Paste { as_new: false }),
                ("d", KeyAction::Duplicate),
                ("D", KeyAction::Duplicate),
            ] {
                assert_eq!(decide(&chord(key), st), want, "{tool:?} {key}");
            }
            let shift_v = KeyInput {
                shift: true,
                ..chord("V")
            };
            assert_eq!(decide(&shift_v, st), KeyAction::Paste { as_new: true });
        }
    }

    /// Criterion 11: Alt, or Shift on C and D, leave the key to the page (Shift+Ctrl+C stays the
    /// browser inspector); no Ctrl is no chord.
    #[test]
    fn alt_and_shift_leave_the_key_alone() {
        let st = state(Tool::Select);
        for key in ["c", "v", "d"] {
            let alt = KeyInput {
                alt: true,
                ..chord(key)
            };
            assert_eq!(decide(&alt, st), KeyAction::Ignore, "alt {key}");
        }
        for key in ["c", "d"] {
            let shift = KeyInput {
                shift: true,
                ..chord(key)
            };
            assert_eq!(decide(&shift, st), KeyAction::Ignore, "shift {key}");
        }
    }

    /// Criterion 11: a held key acts once, the repeats are consumed with no effect.
    #[test]
    fn a_repeat_is_consumed() {
        for key in ["c", "v", "d"] {
            let held = KeyInput {
                repeat: true,
                ..chord(key)
            };
            assert_eq!(
                decide(&held, state(Tool::Select)),
                KeyAction::Consume,
                "{key}"
            );
        }
    }

    /// Criterion 12: a text field, an open entry, a drag and the canvas text editor's caret
    /// leave C and V to the page; Ctrl+D is consumed with the caret so the bookmark dialog never
    /// opens (U5), and left alone with a field focused (a list row keeps it).
    #[test]
    fn typing_and_drags_keep_the_keys() {
        let blocked = [
            KeyState {
                operation_in_flight: true,
                ..state(Tool::Select)
            },
            KeyState {
                entry_open: true,
                ..state(Tool::Select)
            },
        ];
        for st in blocked {
            for key in ["c", "v", "d"] {
                assert_eq!(decide(&chord(key), st), KeyAction::Ignore, "{key}");
            }
        }
        for key in ["c", "v", "d"] {
            let dom = KeyInput {
                dom_blocked: true,
                ..chord(key)
            };
            assert_eq!(
                decide(&dom, state(Tool::Select)),
                KeyAction::Ignore,
                "{key}"
            );
        }
        let editing = KeyState {
            text_editing: true,
            ..state(Tool::Text)
        };
        assert_eq!(decide(&chord("c"), editing), KeyAction::Ignore);
        assert_eq!(decide(&chord("v"), editing), KeyAction::Ignore);
        assert_eq!(decide(&chord("d"), editing), KeyAction::Consume);
    }

    /// Criterion 12: with an unfinished Pen path Copy is allowed and Paste and Duplicate say
    /// "Finish the path" instead.
    #[test]
    fn an_unfinished_pen_path_allows_only_copy() {
        let st = KeyState {
            pen_open: true,
            ..state(Tool::Pen)
        };
        assert_eq!(decide(&chord("c"), st), KeyAction::Copy);
        assert_eq!(
            decide(&chord("v"), st),
            KeyAction::Hint(KeyHint::FinishPenFirst)
        );
        assert_eq!(
            decide(&chord("d"), st),
            KeyAction::Hint(KeyHint::FinishPenFirst)
        );
    }

    /// Criterion 37: an open operation bar consumes Paste, Shift+Paste and Duplicate with no
    /// effect and lets Copy through (it changes nothing).
    #[test]
    fn an_open_bar_consumes_the_writing_chords_only() {
        let st = KeyState {
            preview_open: true,
            ..state(Tool::Node)
        };
        assert_eq!(decide(&chord("c"), st), KeyAction::Copy);
        assert_eq!(decide(&chord("v"), st), KeyAction::Consume);
        assert_eq!(decide(&chord("d"), st), KeyAction::Consume);
        let shift_v = KeyInput {
            shift: true,
            ..chord("v")
        };
        assert_eq!(decide(&shift_v, st), KeyAction::Consume);
        assert!(KeyAction::Paste { as_new: false }.writes_document());
        assert!(KeyAction::Duplicate.writes_document());
        assert!(!KeyAction::Copy.writes_document());
    }

    /// The letters V and D without Ctrl stay what they were: V flips in the Select tool.
    #[test]
    fn the_plain_letters_keep_their_meaning() {
        let plain = KeyInput {
            key: "v",
            ..KeyInput::default()
        };
        assert_eq!(
            decide(&plain, state(Tool::Select)),
            KeyAction::Flip(FlipAxis::Vertical)
        );
    }

    /// `0140` criteria 5 and 6: Alt+Arrow and Ctrl+Alt+Arrow nudge only while this page's frame
    /// runs, in the Select tool with a selection; otherwise they stay the page's own.
    #[test]
    fn alt_arrows_nudge_only_while_the_frame_runs() {
        let arrow = |ctrl, shift| KeyInput {
            key: "ArrowLeft",
            alt: true,
            ctrl,
            shift,
            ..KeyInput::default()
        };
        let mut running = state(Tool::Select);
        running.selected = Selected::One;
        running.frame_running = true;
        assert_eq!(
            decide(&arrow(false, false), running),
            KeyAction::FrameNudge {
                arrow: Arrow::Left,
                fine: false
            }
        );
        assert_eq!(
            decide(&arrow(true, false), running),
            KeyAction::FrameNudge {
                arrow: Arrow::Left,
                fine: true
            }
        );
        assert_eq!(decide(&arrow(false, true), running), KeyAction::Ignore);
        let idle = KeyState {
            frame_running: false,
            ..running
        };
        assert_eq!(decide(&arrow(false, false), idle), KeyAction::Ignore);
        assert_eq!(decide(&arrow(true, false), idle), KeyAction::Ignore);
        let nothing = KeyState {
            selected: Selected::None,
            ..running
        };
        assert_eq!(decide(&arrow(false, false), nothing), KeyAction::Ignore);
        let typing = KeyInput {
            dom_blocked: true,
            ..arrow(false, false)
        };
        assert_eq!(decide(&typing, running), KeyAction::Ignore);
        assert!(
            KeyAction::FrameNudge {
                arrow: Arrow::Left,
                fine: false
            }
            .writes_document()
        );
    }
}
