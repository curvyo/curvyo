//! `specs/3q0n` slice 5 at the wire: the page turns the arm machine's `Press` and `Release` into
//! the owner's jog messages, so a recording controller sees zero bytes for every disarmed case
//! (S5-C2) and exactly one jog cancel on a release (S5-C6); a member's jog is refused (S5-C12).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp)]

use std::time::Duration;

use curvyo_connector_core::{
    ControllerCommand, DeviceId, ErrorCode, Event, Feed, Input, JogAxis, JogDevices, JogDirection,
    JogOut, MachineFact, Message, Millimetres, Mode, Options, PadKey, Peer, Role, admit,
};

/// The page's side: a press is a hold (the pad's reducer past 300 ms), a release is `JogStop`.
struct Page {
    machine: curvyo_connector_core::Machine,
    devices: JogDevices,
    /// Every controller command the machine produced: the recording controller.
    recorded: Vec<ControllerCommand>,
    now: Duration,
}

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

impl Page {
    fn new() -> Self {
        let mut machine = curvyo_connector_core::Machine::new(Options::default());
        machine.handle(Event::ControllerConnected);
        Self {
            machine,
            devices: JogDevices::new(),
            recorded: Vec::new(),
            now: Duration::ZERO,
        }
    }

    fn send(&mut self, message: Message) {
        let out = self.machine.handle(Event::Message(message, owner()));
        self.recorded.extend(out.commands);
    }

    fn feed(&mut self, input: Input) -> Vec<JogOut> {
        self.now += Duration::from_secs(1);
        let outs = self.devices.input(input, self.now);
        for out in &outs {
            match *out {
                JogOut::Press { key } => {
                    let (axis, direction) = match key {
                        PadKey::Up => (JogAxis::Y, JogDirection::Plus),
                        PadKey::Down => (JogAxis::Y, JogDirection::Minus),
                        PadKey::Left => (JogAxis::X, JogDirection::Minus),
                        PadKey::Right => (JogAxis::X, JogDirection::Plus),
                        PadKey::ZPlus => (JogAxis::Z, JogDirection::Plus),
                        PadKey::ZMinus => (JogAxis::Z, JogDirection::Minus),
                    };
                    self.send(Message::JogBy {
                        axis,
                        direction,
                        distance: Millimetres(1.0),
                        feed: Feed(1000.0),
                        hold: true,
                    });
                }
                JogOut::Release => self.send(Message::JogStop),
                JogOut::StepNext | JogOut::Disarmed { .. } => {}
            }
        }
        outs
    }
}

fn stick(x: f32, y: f32) -> Input {
    Input::Snapshot {
        id: DeviceId::Gamepad(0),
        axes: vec![x, y, 0.0, 0.0],
        buttons: vec![0.0; 17],
    }
}

fn arm_pad(page: &mut Page) {
    page.feed(Input::Seen {
        id: DeviceId::Gamepad(0),
    });
    page.feed(Input::Arm {
        id: DeviceId::Gamepad(0),
    });
    page.feed(stick(0.0, 0.0));
}

#[test]
fn s5_c02_a_disarmed_page_sends_zero_bytes_whatever_the_devices_do() {
    let mut page = Page::new();
    page.feed(Input::Seen {
        id: DeviceId::Gamepad(0),
    });
    page.feed(Input::PadFocus { focused: true });
    for input in [
        stick(1.0, 0.0),
        stick(0.0, -1.0),
        Input::Key {
            key: PadKey::Up,
            down: true,
        },
        Input::Key {
            key: PadKey::Up,
            down: false,
        },
        Input::Tick,
    ] {
        page.feed(input);
    }
    assert_eq!(page.recorded, vec![]);
    // Armed and disarmed again by every cause, the stick still at full deflection: still zero.
    arm_pad(&mut page);
    page.feed(Input::Machine {
        fact: MachineFact::Stop,
    });
    page.feed(stick(1.0, 0.0));
    page.feed(Input::Arm {
        id: DeviceId::Gamepad(0),
    });
    page.feed(stick(1.0, 0.0));
    assert_eq!(
        page.recorded,
        vec![],
        "a stick deflected at arming sends nothing"
    );
}

#[test]
fn s5_c06_a_released_stick_sends_exactly_one_cancel() {
    let mut page = Page::new();
    arm_pad(&mut page);
    page.feed(stick(1.0, 0.0));
    assert_eq!(page.recorded.len(), 1);
    assert!(matches!(
        page.recorded[0],
        ControllerCommand::JogHold {
            axis: JogAxis::X,
            ..
        }
    ));
    page.feed(stick(0.0, 0.0));
    page.feed(stick(0.0, 0.0));
    let cancels = page
        .recorded
        .iter()
        .filter(|c| **c == ControllerCommand::JogCancel)
        .count();
    assert_eq!(cancels, 1);
}

#[test]
fn s5_c07_a_blur_while_a_stick_holds_cancels_the_jog_at_once() {
    let mut page = Page::new();
    arm_pad(&mut page);
    page.feed(stick(0.0, 1.0));
    page.feed(Input::WindowBlur);
    assert_eq!(page.recorded.last(), Some(&ControllerCommand::JogCancel));
    let before = page.recorded.len();
    page.feed(stick(0.0, 1.0));
    assert_eq!(page.recorded.len(), before, "disarmed: zero bytes");
}

#[test]
fn s5_c12_a_member_cannot_jog_so_nothing_arming_or_pressing_can_move_the_head() {
    let message = Message::JogBy {
        axis: JogAxis::X,
        direction: JogDirection::Plus,
        distance: Millimetres(1.0),
        feed: Feed(1000.0),
        hold: true,
    };
    assert_eq!(
        admit(Mode::Configured, Some(Role::Member), &message),
        Err(ErrorCode::OwnerRequired)
    );
}
