//! Which jog input devices are armed and which pad key each holds (`specs/3q0n` S5-C1 to S5-C12,
//! ADR w7dv decision 2).
//!
//! The browser reads keys and gamepad snapshots and passes them in with the time; this machine
//! decides. A device that is not armed gives nothing out, whatever comes in. Arming moves
//! nothing: the device first has to be at neutral once. Only one pad key is held at a time over
//! all devices; an input that begins while another device holds waits for its own neutral.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::jog_arm::{ARM_WARNING, ArmClock};
use crate::jog_gamepad::{Mapping, read};

/// An input device: the keyboard, or a gamepad by the Gamepad API's index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceId {
    /// The keyboard.
    Keyboard,
    /// A gamepad or dial.
    Gamepad(u32),
}

/// A key of the jog pad as the screen shows it: an arrow of the cross or the Z column. The page
/// turns it into a machine axis with the profile's origin corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PadKey {
    /// Up arrow.
    Up,
    /// Down arrow.
    Down,
    /// Left arrow.
    Left,
    /// Right arrow.
    Right,
    /// Z up (Page Up, trigger).
    ZPlus,
    /// Z down (Page Down).
    ZMinus,
}

/// Why a device is disarmed (the state line of S5-C7 to S5-C10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DisarmCause {
    /// The maker pressed Arm again.
    User,
    /// The window lost focus or was hidden.
    WindowBlur,
    /// The focus left the Machine pane.
    PaneBlur,
    /// Stop.
    Stop,
    /// A job started.
    JobStarted,
    /// The machine went to Hold.
    Hold,
    /// The machine went to Alarm.
    Alarm,
    /// The connection was lost.
    Lost,
    /// The pane shows another machine.
    MachineChanged,
    /// Ten minutes without jog input.
    Idle,
    /// The device disappeared.
    DeviceGone,
}

/// What happens at the machine that disarms every device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MachineFact {
    /// Stop was pressed.
    Stop,
    /// A job started.
    JobStarted,
    /// Hold.
    Hold,
    /// Alarm.
    Alarm,
    /// The connection was lost.
    Lost,
    /// Another machine is shown.
    MachineChanged,
}

impl MachineFact {
    fn cause(self) -> DisarmCause {
        match self {
            Self::Stop => DisarmCause::Stop,
            Self::JobStarted => DisarmCause::JobStarted,
            Self::Hold => DisarmCause::Hold,
            Self::Alarm => DisarmCause::Alarm,
            Self::Lost => DisarmCause::Lost,
            Self::MachineChanged => DisarmCause::MachineChanged,
        }
    }
}

/// What the page tells the machine.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Input {
    /// A gamepad's state: `axes` in -1..1, `buttons` in 0..1.
    Snapshot {
        /// The gamepad.
        id: DeviceId,
        /// Axis values.
        axes: Vec<f32>,
        /// Button values.
        buttons: Vec<f32>,
    },
    /// A key of the pad went down or up (key repeat is not sent).
    Key {
        /// The key.
        key: PadKey,
        /// Down or up.
        down: bool,
    },
    /// A gamepad was seen (connected).
    Seen {
        /// The gamepad.
        id: DeviceId,
    },
    /// A device disappeared.
    Gone {
        /// The device.
        id: DeviceId,
    },
    /// The maker armed a device.
    Arm {
        /// The device.
        id: DeviceId,
    },
    /// The maker disarmed a device.
    Disarm {
        /// The device.
        id: DeviceId,
    },
    /// The focus is on a cell of the pad's cross or Z column, or left them.
    PadFocus {
        /// On the cells.
        focused: bool,
    },
    /// The window lost focus.
    WindowBlur,
    /// The focus left the pane.
    PaneBlur,
    /// Something at the machine.
    Machine {
        /// What.
        fact: MachineFact,
    },
    /// Arming is refused while a job runs, in Alarm or without a connection.
    Blocked {
        /// Whether it is.
        blocked: bool,
    },
    /// A gamepad's mapping.
    SetMapping {
        /// The gamepad.
        id: DeviceId,
        /// Its mapping.
        mapping: Mapping,
    },
    /// Time passed.
    Tick,
}

/// What the machine asks of the page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum JogOut {
    /// A pad key went down: the pad's press (a step if released within 300 ms, else a hold).
    Press {
        /// The key.
        key: PadKey,
    },
    /// The held pad key was released: the pad ends its press (one `0x85` if it held).
    Release,
    /// The step button was pressed: the strip moves to the next step.
    StepNext,
    /// A device was disarmed.
    Disarmed {
        /// The device.
        id: DeviceId,
        /// Why.
        cause: DisarmCause,
    },
}

/// One device as the Devices row shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeviceView {
    /// The device.
    pub id: DeviceId,
    /// It is connected now.
    pub present: bool,
    /// It is armed.
    pub armed: bool,
    /// Armed, and it first has to be at neutral.
    pub waiting: bool,
    /// Seconds left, only in the last minute before the idle disarm.
    pub disarms_in: Option<u64>,
    /// Why it was last disarmed, until the next arm.
    pub cause: Option<DisarmCause>,
}

#[derive(Debug, Clone)]
struct Armed {
    clock: ArmClock,
    waiting: bool,
}

#[derive(Debug, Clone)]
struct Device {
    id: DeviceId,
    present: bool,
    mapping: Mapping,
    armed: Option<Armed>,
    cause: Option<DisarmCause>,
    want: Option<PadKey>,
    step_down: bool,
}

impl Device {
    fn new(id: DeviceId) -> Self {
        Self {
            id,
            present: id == DeviceId::Keyboard,
            mapping: Mapping::default(),
            armed: None,
            cause: None,
            want: None,
            step_down: false,
        }
    }
}

/// The arm state of all devices of one window; never stored (S5-C13).
#[derive(Debug, Clone)]
pub struct JogDevices {
    devices: Vec<Device>,
    keys: Vec<PadKey>,
    pad_focus: bool,
    blocked: bool,
    holder: Option<(DeviceId, PadKey)>,
}

impl Default for JogDevices {
    fn default() -> Self {
        Self::new()
    }
}

impl JogDevices {
    /// A machine with the keyboard, nothing armed, arming not blocked.
    #[must_use]
    pub fn new() -> Self {
        Self {
            devices: vec![Device::new(DeviceId::Keyboard)],
            keys: Vec::new(),
            pad_focus: false,
            blocked: false,
            holder: None,
        }
    }

    /// Takes `input` at `now`; what the page has to do, in order.
    pub fn input(&mut self, input: Input, now: Duration) -> Vec<JogOut> {
        let mut out = Vec::new();
        match input {
            Input::Snapshot { id, axes, buttons } => {
                if self.snapshot(id, &axes, &buttons, now) {
                    out.push(JogOut::StepNext);
                }
            }
            Input::Key { key, down } => self.key(key, down, now),
            Input::Seen { id } => self.device(id).present = true,
            Input::Gone { id } => {
                self.device(id).present = false;
                self.disarm(id, DisarmCause::DeviceGone, &mut out);
            }
            Input::Arm { id } => self.arm(id, now),
            Input::Disarm { id } => self.disarm(id, DisarmCause::User, &mut out),
            Input::PadFocus { focused } => self.focus(focused),
            Input::WindowBlur => self.disarm_all(DisarmCause::WindowBlur, &mut out),
            Input::PaneBlur => self.disarm_all(DisarmCause::PaneBlur, &mut out),
            Input::Machine { fact } => self.disarm_all(fact.cause(), &mut out),
            Input::Blocked { blocked } => self.blocked = blocked,
            Input::SetMapping { id, mapping } => self.device(id).mapping = mapping.clamped(),
            Input::Tick => self.tick(now, &mut out),
        }
        self.reconcile(&mut out);
        out
    }

    /// Every device as the Devices row shows it at `now`.
    #[must_use]
    pub fn view(&self, now: Duration) -> Vec<DeviceView> {
        self.devices
            .iter()
            .map(|d| DeviceView {
                id: d.id,
                present: d.present,
                armed: d.armed.is_some(),
                waiting: d.armed.as_ref().is_some_and(|a| a.waiting),
                disarms_in: d.armed.as_ref().and_then(|a| {
                    let left = a.clock.remaining(now);
                    (left <= ARM_WARNING)
                        .then(|| left.as_secs() + u64::from(left.subsec_nanos() > 0))
                }),
                cause: d.cause,
            })
            .collect()
    }

    /// The pad key held now, and by which device.
    #[must_use]
    pub fn holder(&self) -> Option<(DeviceId, PadKey)> {
        self.holder
    }

    fn device(&mut self, id: DeviceId) -> &mut Device {
        let at = self.devices.iter().position(|d| d.id == id);
        let at = at.unwrap_or_else(|| {
            self.devices.push(Device::new(id));
            self.devices.len() - 1
        });
        &mut self.devices[at]
    }

    fn arm(&mut self, id: DeviceId, now: Duration) {
        if self.blocked {
            return;
        }
        let waiting = id != DeviceId::Keyboard || !self.keys.is_empty();
        let device = self.device(id);
        if !device.present || device.armed.is_some() {
            return;
        }
        device.armed = Some(Armed {
            clock: ArmClock::arm(now),
            waiting,
        });
        device.cause = None;
        device.want = None;
    }

    fn disarm(&mut self, id: DeviceId, cause: DisarmCause, out: &mut Vec<JogOut>) {
        let device = self.device(id);
        if device.armed.take().is_none() {
            return;
        }
        device.want = None;
        device.step_down = false;
        device.cause = (cause != DisarmCause::User).then_some(cause);
        out.push(JogOut::Disarmed { id, cause });
    }

    fn disarm_all(&mut self, cause: DisarmCause, out: &mut Vec<JogOut>) {
        let ids: Vec<DeviceId> = self.devices.iter().map(|d| d.id).collect();
        // The held jog ends before the words about it.
        self.release_if_held_by_disarmed(&ids, out);
        for id in ids {
            self.disarm(id, cause, out);
        }
    }

    fn release_if_held_by_disarmed(&mut self, ids: &[DeviceId], out: &mut Vec<JogOut>) {
        if self.holder.is_some_and(|(id, _)| ids.contains(&id)) {
            self.holder = None;
            out.push(JogOut::Release);
        }
    }

    fn tick(&mut self, now: Duration, out: &mut Vec<JogOut>) {
        let expired: Vec<DeviceId> = self
            .devices
            .iter()
            .filter(|d| d.armed.as_ref().is_some_and(|a| a.clock.expired(now)))
            .map(|d| d.id)
            .collect();
        self.release_if_held_by_disarmed(&expired, out);
        for id in expired {
            self.disarm(id, DisarmCause::Idle, out);
        }
    }

    /// Takes a gamepad's state; whether the step button was pressed just now.
    fn snapshot(&mut self, id: DeviceId, axes: &[f32], buttons: &[f32], now: Duration) -> bool {
        let held = self.holder.filter(|&(h, _)| h == id).map(|(_, k)| k);
        let device = self.device(id);
        device.present = true;
        let Some(armed) = device.armed.as_mut() else {
            return false;
        };
        let reading = read(device.mapping, axes, buttons, held);
        let step_pressed = reading.step && !device.step_down;
        device.step_down = reading.step;
        if armed.waiting {
            // Arming moves nothing: the first neutral snapshot opens the device.
            armed.waiting = !reading.neutral();
            device.want = None;
            return false;
        }
        device.want = reading.want;
        if reading.want.is_some() || step_pressed {
            armed.clock.touch(now);
        }
        step_pressed
    }

    fn key(&mut self, key: PadKey, down: bool, now: Duration) {
        if down {
            if !self.keys.contains(&key) {
                self.keys.push(key);
            }
        } else {
            self.keys.retain(|&k| k != key);
        }
        self.keyboard_want(down.then_some(now));
    }

    fn focus(&mut self, focused: bool) {
        if self.pad_focus == focused {
            return;
        }
        self.pad_focus = focused;
        if !focused {
            // The key-ups of a pad that lost the focus never arrive.
            self.keys.clear();
        }
        // Keys already down when the focus arrives do not move anything until released.
        if let Some(Armed { waiting, .. }) = self.devices[0].armed.as_mut() {
            *waiting |= focused && !self.keys.is_empty();
        }
        self.keyboard_want(None);
    }

    /// The keyboard wants the last key still down, only while armed, past its neutral, and with
    /// the pad focused (S5-C5).
    fn keyboard_want(&mut self, touch: Option<Duration>) {
        let last = self.keys.last().copied();
        let focused = self.pad_focus;
        let keyboard = &mut self.devices[0];
        let Some(armed) = keyboard.armed.as_mut() else {
            keyboard.want = None;
            return;
        };
        if armed.waiting && last.is_none() {
            armed.waiting = false;
        }
        keyboard.want = last.filter(|_| focused && !armed.waiting);
        if let (Some(now), Some(_)) = (touch, keyboard.want) {
            armed.clock.touch(now);
        }
    }

    /// Brings the held key in line with what the devices want: one holder at a time, and an
    /// input that begins while another device holds waits for its own neutral.
    fn reconcile(&mut self, out: &mut Vec<JogOut>) {
        if let Some((id, key)) = self.holder
            && self
                .devices
                .iter()
                .find(|d| d.id == id)
                .and_then(|d| d.want)
                != Some(key)
        {
            self.holder = None;
            out.push(JogOut::Release);
        }
        if self.holder.is_none()
            && let Some((id, key)) = self
                .devices
                .iter()
                .find_map(|d| d.want.map(|key| (d.id, key)))
        {
            self.holder = Some((id, key));
            out.push(JogOut::Press { key });
        }
        let holder = self.holder.map(|(id, _)| id);
        for device in &mut self.devices {
            if device.want.is_some()
                && Some(device.id) != holder
                && let Some(armed) = device.armed.as_mut()
            {
                armed.waiting = true;
                device.want = None;
            }
        }
    }
}

#[cfg(test)]
mod tests;
