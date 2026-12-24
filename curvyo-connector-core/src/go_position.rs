//! The legs of Go to position: typed work coordinates and one status to jog legs in machine
//! coordinates, or the refusal in words (`specs/kf5v` GP2 to GP4).

use crate::jog::{Feed, JogAxis, TravelBox};
use crate::message::{Message, State};
use crate::millimetres::Millimetres;
use crate::move_path::{Leg, PathError, check_path};
use crate::settings_table::{SettingKey, SettingsTable};

/// How near a typed axis has to be to the head's position to count as already there.
pub const SAME_PLACE: Millimetres = Millimetres(0.01);

/// The words the status carries for a controller word that is not a state: `Controller state: Door`.
const WORD_PREFIX: &str = "Controller state: ";
/// The controller words that refuse a motion.
const BUSY_WORDS: [&str; 3] = ["Door", "Check", "Sleep"];

/// What one status says about the head, and what the connector knows of the travel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Here<'a> {
    /// The connector's state.
    pub state: State,
    /// The controller word of the status (`Door`, `Check`, `Sleep`, ...), when it has one.
    pub word: Option<&'a str>,
    /// The job holds at a tool change's `M0`.
    pub tool_change: bool,
    /// The head's work position.
    pub position: Option<[Millimetres; 3]>,
    /// The head's machine position.
    pub machine_position: Option<[Millimetres; 3]>,
    /// The controller has been homed since the connector identified it.
    pub homed: bool,
    /// `$22=1`, when the controller said.
    pub homing_on: Option<bool>,
    /// The travel in machine coordinates, when `$130` and `$131` are known.
    pub travel: Option<TravelBox>,
}

impl<'a> Here<'a> {
    /// The facts of a `Status` message; `None` for any other message. `homing_on` and `travel` come
    /// from the controller's settings, which a status does not carry.
    #[must_use]
    pub fn of_status(
        message: &'a Message,
        homing_on: Option<bool>,
        travel: Option<TravelBox>,
    ) -> Option<Self> {
        let Message::Status {
            state,
            position,
            detail,
            homed,
            machine_position,
            tool_change,
            ..
        } = message
        else {
            return None;
        };
        Some(Self {
            state: *state,
            word: detail
                .as_deref()
                .and_then(|d| d.strip_prefix(WORD_PREFIX))
                .map(|w| w.trim_end_matches('.')),
            tool_change: tool_change.is_some(),
            position: *position,
            machine_position: *machine_position,
            homed: *homed,
            homing_on,
            travel,
        })
    }
}

/// The travel (`$130` to `$132`, Z only when `$132` is known) and homing (`$22`) of a read settings
/// table: what [`Here`] needs besides the status. An unread number leaves its part `None`.
#[must_use]
pub fn travel_and_homing(table: &SettingsTable) -> (Option<TravelBox>, Option<bool>) {
    let number = |n: u16| {
        table
            .get(&SettingKey::of(n))
            .and_then(|t| t.to_string().trim().parse::<f64>().ok())
            .filter(|v| v.is_finite())
    };
    let travel = number(130)
        .zip(number(131))
        .filter(|(x, y)| *x > 0.0 && *y > 0.0)
        .map(|(x, y)| {
            let within = TravelBox::new([x, y], [false, false]);
            number(132)
                .filter(|z| *z > 0.0)
                .map_or(within, |z| within.with_z(z))
        });
    (travel, number(22).map(|v| v != 0.0))
}

/// Why there is no leg.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum PositionError {
    /// A typed number is not finite.
    #[error("Not a number")]
    NotANumber(JogAxis),
    /// Every axis is left empty.
    #[error("Nothing typed")]
    NothingTyped,
    /// The connector's state or a controller word refuses a motion; the connector's own words.
    #[error("{0}")]
    State(String),
    /// A job is paused in a tool change's hold: a jog would be taken, Go to position is not.
    #[error("A job is running.")]
    ChangeHold,
    /// The status carries no work or no machine position.
    #[error("No position from the machine")]
    NoPosition,
    /// Homing is on and the machine is not homed.
    #[error("Home first.")]
    HomeFirst,
    /// A target lies outside the travel, in work coordinates.
    #[error("{words}")]
    Outside {
        /// The first axis outside, in the order X, Y, Z.
        axis: JogAxis,
        /// "X 520.000 is outside the travel, −120.000 to 280.000 mm".
        words: String,
    },
    /// The feed is not a positive number.
    #[error("The speed is not a number")]
    Feed,
}

/// Three decimals with the minus as U+2212 (UX notes section 3).
fn shown(value: f64) -> String {
    format!("{value:.3}").replace('-', "\u{2212}")
}

fn letter(axis: JogAxis) -> char {
    match axis {
        JogAxis::X => 'X',
        JogAxis::Y => 'Y',
        JogAxis::Z => 'Z',
    }
}

/// The connector's refusal of a motion in `here`, in its words; `None` when it takes one.
fn state_refusal(here: &Here) -> Option<PositionError> {
    let busy = here
        .word
        .filter(|w| BUSY_WORDS.contains(w))
        .map(|w| PositionError::State(format!("Controller state: {w}.")));
    let words = match here.state {
        State::Idle | State::Ready | State::Done { .. } => return busy,
        State::Paused if here.tool_change => return Some(PositionError::ChangeHold),
        State::Alarm => "Alarm.",
        State::Homing => "Homing.",
        State::Jogging => "Jogging.",
        State::Running | State::Paused => "A job is running.",
        State::Receiving => "A job is arriving.",
        State::AwaitingLocalStart => "A start waits at the machine.",
        State::Framing => "Framing.",
        State::Focusing => "Focus point.",
        State::Pulsing => "Pulse.",
        State::NoController => "No controller.",
    };
    Some(PositionError::State(words.to_owned()))
}

/// The first axis of `legs`, run from machine position `from`, that ends outside `travel`, with the
/// travel's range converted to work coordinates by `offset` (machine minus work).
fn outside_words(
    legs: &[Leg],
    from: [f64; 3],
    travel: &TravelBox,
    offset: [f64; 3],
    typed: [Option<Millimetres>; 3],
) -> Option<PositionError> {
    let range = [
        Some([travel.min[0], travel.max[0]]),
        Some([travel.min[1], travel.max[1]]),
        travel.z,
    ];
    let mut at = from;
    for leg in legs {
        at = leg.target(at);
        for (axis, i) in [(JogAxis::X, 0), (JogAxis::Y, 1), (JogAxis::Z, 2)] {
            let (Some([low, high]), Some(typed)) = (range[i], typed[i]) else {
                continue;
            };
            if at[i] < low - EDGE || at[i] > high + EDGE {
                return Some(PositionError::Outside {
                    axis,
                    words: format!(
                        "{} {} is outside the travel, {} to {} mm",
                        letter(axis),
                        shown(typed.0),
                        shown(low - offset[i]),
                        shown(high - offset[i]),
                    ),
                });
            }
        }
    }
    None
}

/// How far past the travel's edge `check_path` still counts inside.
const EDGE: f64 = 0.001;

/// The legs that take the head to `typed`, work coordinates in millimetres (`None` leaves an axis
/// where it is), from the head in `here`, at `feed`. A Z that goes up is the first leg, a Z that
/// goes down the last; an axis within [`SAME_PLACE`] of the head is dropped; no leg is returned
/// when nothing is left to move. The machine target of an axis is its typed value plus the work
/// offset `machine_position - position` of the same status.
///
/// # Errors
/// [`PositionError`], in the order of the notes GP4: the typed numbers, the state, the position,
/// homing, then the travel (only when the machine is homed and the travel is known).
pub fn position_legs(
    typed: [Option<Millimetres>; 3],
    here: &Here,
    feed: Feed,
) -> Result<Vec<Leg>, PositionError> {
    for (axis, value) in [JogAxis::X, JogAxis::Y, JogAxis::Z].into_iter().zip(typed) {
        if value.is_some_and(|v| !v.0.is_finite()) {
            return Err(PositionError::NotANumber(axis));
        }
    }
    if typed.iter().all(Option::is_none) {
        return Err(PositionError::NothingTyped);
    }
    if let Some(refusal) = state_refusal(here) {
        return Err(refusal);
    }
    let (Some(work), Some(machine)) = (here.position, here.machine_position) else {
        return Err(PositionError::NoPosition);
    };
    if !(feed.0.is_finite() && feed.0 > 0.0) {
        return Err(PositionError::Feed);
    }
    let offset = [0, 1, 2].map(|i| machine[i].0 - work[i].0);
    // The machine target of each axis that has to move.
    let target: [Option<Millimetres>; 3] = [0, 1, 2].map(|i| {
        typed[i]
            .filter(|t| (t.0 - work[i].0).abs() > SAME_PLACE.0)
            .map(|t| Millimetres(t.0 + offset[i]))
    });
    let z_up = typed[2].is_some_and(|t| t.0 > work[2].0) && target[2].is_some();
    let across = Leg {
        x: target[0],
        y: target[1],
        z: None,
        feed,
    };
    let lift = Leg {
        x: None,
        y: None,
        z: target[2],
        feed,
    };
    let has_xy = target[0].is_some() || target[1].is_some();
    let mut legs = Vec::with_capacity(2);
    if z_up && target[2].is_some() {
        legs.push(lift);
    }
    if has_xy {
        legs.push(across);
    }
    if !z_up && target[2].is_some() {
        legs.push(lift);
    }
    if legs.is_empty() {
        return Ok(legs);
    }
    let from = machine.map(|m| m.0);
    check_path(
        &legs,
        from,
        here.travel.as_ref(),
        here.homed,
        here.homing_on,
    )
    .map_err(|e| match e {
        PathError::HomeRequired => PositionError::HomeFirst,
        PathError::Malformed => PositionError::Feed,
        PathError::OutsideTravel => here
            .travel
            .as_ref()
            .and_then(|t| outside_words(&legs, from, t, offset, typed))
            .unwrap_or(PositionError::State("Outside the travel.".to_owned())),
    })?;
    Ok(legs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mm(values: [f64; 3]) -> [Millimetres; 3] {
        values.map(Millimetres)
    }

    /// Work position (10, 20, -2) with the work zero at machine (-100, -50, -20), homed, a
    /// 400 x 300 x 40 travel: the machine range of X is -400 to 0, so -300 to 100 in work.
    fn here() -> Here<'static> {
        Here {
            state: State::Idle,
            word: None,
            tool_change: false,
            position: Some(mm([10.0, 20.0, -2.0])),
            machine_position: Some(mm([-90.0, -30.0, -22.0])),
            homed: true,
            homing_on: Some(true),
            travel: Some(TravelBox::new([400.0, 300.0], [false, false]).with_z(40.0)),
        }
    }

    fn typed(x: Option<f64>, y: Option<f64>, z: Option<f64>) -> [Option<Millimetres>; 3] {
        [x, y, z].map(|v| v.map(Millimetres))
    }

    fn go(t: [Option<Millimetres>; 3], here: &Here) -> Result<Vec<Leg>, PositionError> {
        position_legs(t, here, Feed(3000.0))
    }

    #[test]
    fn empty_axes_stay_and_the_target_is_in_machine_coordinates() {
        let legs = go(typed(Some(50.0), None, None), &here()).unwrap();
        assert_eq!(legs.len(), 1);
        assert_eq!(legs[0].x, Some(Millimetres(-50.0)));
        assert_eq!(legs[0].y, None);
        assert_eq!(legs[0].z, None);
    }

    #[test]
    fn xy_only_is_one_leg_and_does_not_raise_z() {
        let legs = go(typed(Some(50.0), Some(30.0), None), &here()).unwrap();
        assert_eq!(legs.len(), 1);
        assert_eq!(legs[0].z, None);
        assert_eq!(legs[0].y, Some(Millimetres(-20.0)));
    }

    #[test]
    fn z_up_goes_first() {
        let legs = go(typed(Some(50.0), Some(30.0), Some(5.0)), &here()).unwrap();
        assert_eq!(legs.len(), 2);
        assert_eq!((legs[0].x, legs[0].z), (None, Some(Millimetres(-15.0))));
        assert_eq!((legs[1].x, legs[1].z), (Some(Millimetres(-50.0)), None));
    }

    #[test]
    fn z_down_goes_last() {
        let legs = go(typed(Some(50.0), Some(30.0), Some(-3.0)), &here()).unwrap();
        assert_eq!(legs.len(), 2);
        assert_eq!((legs[0].x, legs[0].z), (Some(Millimetres(-50.0)), None));
        assert_eq!((legs[1].x, legs[1].z), (None, Some(Millimetres(-23.0))));
    }

    #[test]
    fn only_z_is_one_leg_and_a_z_equal_within_the_tolerance_is_dropped() {
        assert_eq!(go(typed(None, None, Some(4.0)), &here()).unwrap().len(), 1);
        let legs = go(typed(Some(50.0), None, Some(-2.005)), &here()).unwrap();
        assert_eq!(legs.len(), 1);
        assert_eq!(legs[0].z, None);
    }

    #[test]
    fn a_target_equal_to_the_position_is_no_leg() {
        let legs = go(typed(Some(10.004), Some(20.0), Some(-2.0)), &here()).unwrap();
        assert_eq!(legs, Vec::<Leg>::new());
    }

    #[test]
    fn nothing_typed_and_a_number_that_is_not_finite_are_refused() {
        assert_eq!(
            go(typed(None, None, None), &here()),
            Err(PositionError::NothingTyped)
        );
        assert_eq!(
            go(typed(None, Some(f64::NAN), None), &here()),
            Err(PositionError::NotANumber(JogAxis::Y))
        );
    }

    #[test]
    fn outside_the_travel_is_refused_with_axis_and_range_in_work_coordinates_when_homed() {
        let error = go(typed(Some(520.0), None, None), &here()).unwrap_err();
        assert_eq!(
            error.to_string(),
            "X 520.000 is outside the travel, \u{2212}300.000 to 100.000 mm"
        );
        assert!(matches!(
            error,
            PositionError::Outside {
                axis: JogAxis::X,
                ..
            }
        ));
        let deep = go(typed(None, None, Some(-30.0)), &here()).unwrap_err();
        assert!(deep.to_string().starts_with("Z \u{2212}30.000 is outside"));
    }

    #[test]
    fn nothing_is_checked_when_the_machine_is_not_homed_and_homing_is_off() {
        let open = Here {
            homed: false,
            homing_on: Some(false),
            ..here()
        };
        assert_eq!(go(typed(Some(520.0), None, None), &open).unwrap().len(), 1);
        let unknown = Here {
            travel: None,
            ..here()
        };
        assert_eq!(
            go(typed(Some(520.0), None, None), &unknown).unwrap().len(),
            1
        );
    }

    #[test]
    fn home_first_when_homing_is_on_and_the_machine_is_not_homed() {
        let cold = Here {
            homed: false,
            ..here()
        };
        let error = go(typed(Some(50.0), None, None), &cold).unwrap_err();
        assert_eq!(error, PositionError::HomeFirst);
        assert_eq!(error.to_string(), "Home first.");
    }

    #[test]
    fn every_refused_state_has_the_connectors_words() {
        let words = [
            (State::Alarm, "Alarm."),
            (State::Homing, "Homing."),
            (State::Jogging, "Jogging."),
            (State::Running, "A job is running."),
            (State::Paused, "A job is running."),
            (State::Receiving, "A job is arriving."),
            (State::AwaitingLocalStart, "A start waits at the machine."),
            (State::Framing, "Framing."),
            (State::Focusing, "Focus point."),
            (State::Pulsing, "Pulse."),
            (State::NoController, "No controller."),
        ];
        for (state, expected) in words {
            let there = Here { state, ..here() };
            let error = go(typed(Some(50.0), None, None), &there).unwrap_err();
            assert_eq!(error.to_string(), expected, "{state:?}");
        }
        for word in ["Door", "Check", "Sleep"] {
            let there = Here {
                word: Some(word),
                ..here()
            };
            let error = go(typed(Some(50.0), None, None), &there).unwrap_err();
            assert_eq!(error.to_string(), format!("Controller state: {word}."));
        }
        for state in [State::Idle, State::Ready] {
            let there = Here { state, ..here() };
            assert!(go(typed(Some(50.0), None, None), &there).is_ok());
        }
    }

    #[test]
    fn a_tool_change_hold_is_refused() {
        let held = Here {
            state: State::Paused,
            tool_change: true,
            ..here()
        };
        assert_eq!(
            go(typed(Some(50.0), None, None), &held),
            Err(PositionError::ChangeHold)
        );
    }

    #[test]
    fn without_both_positions_there_is_no_position() {
        for gap in 0..2 {
            let there = Here {
                position: (gap != 0).then(|| mm([0.0; 3])),
                machine_position: (gap != 1).then(|| mm([0.0; 3])),
                ..here()
            };
            assert_eq!(
                go(typed(Some(50.0), None, None), &there),
                Err(PositionError::NoPosition)
            );
        }
    }

    #[test]
    fn a_status_message_becomes_the_head() {
        let message = Message::Status {
            state: State::Idle,
            job: None,
            position: Some(mm([1.0, 2.0, 3.0])),
            alarm: None,
            detail: Some("Controller state: Door".to_owned()),
            pause_pending: false,
            requested_by: None,
            job_name: None,
            sent_by: None,
            homed: true,
            machine_position: Some(mm([-1.0, -2.0, -3.0])),
            work_offset: None,
            frame_id: None,
            target: None,
            tool_change: None,
            addon_failure: None,
            hook_armed: false,
            change: None,
            stopped_at: None,
            exit_after_job: false,
            stopped_by: None,
            wait: None,
        };
        let here = Here::of_status(&message, Some(true), None).unwrap();
        assert_eq!(here.word, Some("Door"));
        assert!(here.homed && !here.tool_change);
        assert_eq!(Here::of_status(&Message::GetStatus, None, None), None);
    }
}
