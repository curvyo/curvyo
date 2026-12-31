//! `curvyoctl points` (`specs/3q0n` S4c-C14, ADR sznq decision 7): list, set, make active, go to
//! and clear the controller's stored positions and work zeros through the connector, with the
//! messages and rules of the panel. Own points are the app's data and are not offered.

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use curvyo_connector_core::{
    AxesPick, ErrorCode, Feed, GoTarget, Head, Message, Millimetres, PointKey, PointSet,
    PointsTable, SettingKey, SettingsTable, State, WriteOutcome, go_legs, lower_legs,
};
use curvyo_connector_io::frames::Frame;

use crate::connect::{self, Owner, refusal};
use crate::context::Context;
use crate::error::CtlError;
use crate::help::usage_of;

/// How often a keep-alive goes out while a path runs (the dead man waits 300 ms).
const KEEP: Duration = Duration::from_millis(100);
/// The longest a path may run before `curvyoctl` stops waiting for it.
const LONGEST: Duration = Duration::from_secs(600);

/// What `points` does.
#[derive(Debug, Clone, PartialEq)]
pub enum PointsVerb {
    /// `list`.
    List,
    /// `set <row> [--here | --x --y --z] [--axes X,Y,Z]`.
    Set {
        /// The row.
        key: PointKey,
        /// What is written.
        how: PointSet,
    },
    /// `active <G54..G59>`.
    Active(PointKey),
    /// `go <row> [--raise <mm>] [--lower]`.
    Go {
        /// The row.
        key: PointKey,
        /// The Change height, a work Z, for a machine that is not in laser mode.
        raise: Option<f64>,
        /// The second step: lower Z to the row's Z.
        lower: bool,
    },
    /// `clear G92`.
    Clear,
}

/// The options of a `points` line, as the argument parser collected them.
#[derive(Debug, Clone, Default)]
pub struct PointsOptions {
    /// `--here`.
    pub here: bool,
    /// `--lower`.
    pub lower: bool,
    /// `--x`, `--y`, `--z`.
    pub xyz: [Option<String>; 3],
    /// `--axes`.
    pub axes: Option<String>,
    /// `--raise`.
    pub raise: Option<String>,
}

fn usage(text: impl Into<String>) -> CtlError {
    CtlError::Usage {
        text: text.into(),
        usage: usage_of("points"),
    }
}

fn number(option: &str, text: &str) -> Result<f64, CtlError> {
    text.trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(|| usage(format!("{option} needs a number in mm")))
}

fn axes(text: &str) -> Result<AxesPick, CtlError> {
    let mut pick = AxesPick {
        x: false,
        y: false,
        z: false,
    };
    for part in text.split(',') {
        match part.trim().to_ascii_uppercase().as_str() {
            "X" => pick.x = true,
            "Y" => pick.y = true,
            "Z" => pick.z = true,
            other => return Err(usage(format!("--axes names X, Y and Z, not {other:?}"))),
        }
    }
    Ok(pick)
}

fn row(text: &str) -> Result<PointKey, CtlError> {
    text.parse::<PointKey>()
        .map_err(|_| usage(format!("{text} is not G28, G30, G54 to G59 or G92")))
}

impl PointsVerb {
    /// The sub-verb of a `points` line.
    ///
    /// # Errors
    /// A usage error (exit 2) naming the fault.
    pub fn parse(positionals: &[String], options: &PointsOptions) -> Result<Self, CtlError> {
        let (verb, rest) = positionals
            .split_first()
            .ok_or_else(|| usage("points needs list, set, active, go or clear"))?;
        let one = |what: &str| match rest {
            [only] => Ok(only.clone()),
            [] => Err(usage(format!("points {verb} needs {what}"))),
            [_, extra, ..] => Err(usage(format!("unexpected argument {extra}"))),
        };
        match verb.as_str() {
            "list" => match rest.first() {
                None => Ok(Self::List),
                Some(extra) => Err(usage(format!("unexpected argument {extra}"))),
            },
            "set" => Self::parse_set(row(&one("<row>")?)?, options),
            "active" => {
                let key = row(&one("<G54..G59>")?)?;
                if key.system().is_none() {
                    return Err(usage("points active takes G54 to G59"));
                }
                Ok(Self::Active(key))
            }
            "go" => Ok(Self::Go {
                key: row(&one("<row>")?)?,
                raise: options
                    .raise
                    .as_deref()
                    .map(|t| number("--raise", t))
                    .transpose()?,
                lower: options.lower,
            }),
            "clear" => match row(&one("G92")?)? {
                PointKey::G92 => Ok(Self::Clear),
                _ => Err(usage("points clear takes G92")),
            },
            other => Err(usage(format!("unknown points command {other}"))),
        }
    }

    fn parse_set(key: PointKey, options: &PointsOptions) -> Result<Self, CtlError> {
        let typed = options.xyz.iter().any(Option::is_some);
        if typed && options.here {
            return Err(usage("points set takes --here or --x --y --z, not both"));
        }
        if !typed && !options.here {
            return Err(usage("points set needs --here or --x/--y/--z"));
        }
        let stored = matches!(key, PointKey::G28 | PointKey::G30);
        if stored && (typed || options.axes.is_some()) {
            return Err(usage(format!(
                "{key} takes only --here: it stores the head's position"
            )));
        }
        if typed && key == PointKey::G92 {
            return Err(usage("--x/--y/--z are for G54 to G59; G92 takes --here"));
        }
        if typed && options.axes.is_some() {
            return Err(usage("--axes goes with --here"));
        }
        let how = if typed {
            let [x, y, z] = [
                ("--x", &options.xyz[0]),
                ("--y", &options.xyz[1]),
                ("--z", &options.xyz[2]),
            ]
            .map(|(name, text)| text.as_deref().map(|t| number(name, t)).transpose());
            PointSet::Values {
                x: x?.map(Millimetres),
                y: y?.map(Millimetres),
                z: z?.map(Millimetres),
            }
        } else {
            PointSet::Here {
                axes: options
                    .axes
                    .as_deref()
                    .map(axes)
                    .transpose()?
                    .unwrap_or(AxesPick::ALL),
            }
        };
        Ok(Self::Set { key, how })
    }
}

/// The answer to `message`, an `Error` turned into its words.
fn ask(owner: &mut Owner, message: &Message) -> Result<Message, CtlError> {
    let who = owner.entry.name.clone();
    match connect::request(&mut owner.connection, message, &who)? {
        Message::Error {
            code:
                ErrorCode::WrongState
                | ErrorCode::NotRead
                | ErrorCode::NotAvailable
                | ErrorCode::HomeRequired
                | ErrorCode::OutsideTravel,
            message,
        } => Err(CtlError::refused(format!("{who}: {message}"))),
        Message::Error { code, .. } => Err(refusal(code, &who, &owner.connection.greeting.version)),
        answer => Ok(answer),
    }
}

fn read(owner: &mut Owner) -> Result<PointsTable, CtlError> {
    match ask(owner, &Message::ReadPoints)? {
        Message::PointsRead { points, .. } => Ok(points),
        other => Err(CtlError::refused(format!("unexpected answer: {other:?}"))),
    }
}

pub(crate) fn settings(owner: &mut Owner) -> Result<SettingsTable, CtlError> {
    match ask(owner, &Message::ReadSettings)? {
        Message::SettingsRead { table, .. } => Ok(table),
        other => Err(CtlError::refused(format!("unexpected answer: {other:?}"))),
    }
}

/// The fixed words of a row.
fn name_of(key: PointKey) -> String {
    match key {
        PointKey::G28 => "Park position".to_owned(),
        PointKey::G30 => "Second position".to_owned(),
        PointKey::G92 => "Temporary offset".to_owned(),
        other => format!("Work zero {}", other.system().unwrap_or(0)),
    }
}

fn list_text(points: &PointsTable) -> String {
    let mut text = String::new();
    let order = [
        PointKey::G54,
        PointKey::G55,
        PointKey::G56,
        PointKey::G57,
        PointKey::G58,
        PointKey::G59,
        PointKey::G92,
        PointKey::G28,
        PointKey::G30,
    ];
    for key in order {
        let Some(values) = points.offsets.get(&key) else {
            let _ = writeln!(text, "{key}  {}  not read", name_of(key));
            continue;
        };
        let shown = values.map(|v| v.map_or("-".to_owned(), |m| format!("{:.3}", m.0)));
        let active = if points.active == Some(key) {
            "  active"
        } else {
            ""
        };
        let _ = writeln!(
            text,
            "{key}  {}  X {} Y {} Z {}{active}",
            name_of(key),
            shown[0],
            shown[1],
            shown[2]
        );
    }
    text
}

fn words(outcome: &WriteOutcome) -> String {
    match outcome {
        WriteOutcome::Written => "written".to_owned(),
        WriteOutcome::Refused { text } => format!("refused, {text}"),
        WriteOutcome::Locked => "not sent, locked at the connector".to_owned(),
        other => format!("{other:?}"),
    }
}

fn write(
    owner: &mut Owner,
    key: PointKey,
    how: PointSet,
) -> Result<(String, Option<CtlError>), CtlError> {
    let Message::PointsWritten { outcome, .. } = ask(owner, &Message::SetPoint { key, how })?
    else {
        return Err(CtlError::refused("unexpected answer"));
    };
    let text = format!("{key}: {}\n", words(&outcome));
    let failed = (outcome != WriteOutcome::Written).then(|| CtlError::refused("not written"));
    Ok((text, failed))
}

/// A fresh status of the controller.
pub(crate) fn status(owner: &mut Owner) -> Result<Message, CtlError> {
    owner
        .connection
        .send(&Message::GetStatus)
        .map_err(|e| CtlError::refused(format!("{e}")))?;
    let deadline = Instant::now() + connect::ANSWER;
    loop {
        match owner.connection.recv(deadline) {
            Ok(Frame::Core(status @ Message::Status { .. })) => return Ok(status),
            Ok(_) => {}
            Err(e) => return Err(CtlError::refused(format!("{e}"))),
        }
    }
}

/// The head's machine position from a fresh status.
fn position(owner: &mut Owner) -> Result<[f64; 3], CtlError> {
    match status(owner)? {
        Message::Status {
            machine_position: Some(m),
            ..
        } => Ok(m.map(|v| v.0)),
        _ => Err(CtlError::refused("the head's position is not known yet")),
    }
}

fn rates(table: &SettingsTable) -> [Option<Feed>; 3] {
    [110, 111, 112].map(|n| {
        table
            .get(&SettingKey::of(n))
            .and_then(|t| t.to_string().trim().parse::<f64>().ok())
            .filter(|v| *v > 0.0)
            .map(Feed)
    })
}

/// Sends the path and keeps it alive until the connector says the head stands.
pub(crate) fn run_path(
    owner: &mut Owner,
    legs: Vec<curvyo_connector_core::Leg>,
) -> Result<(), CtlError> {
    let who = owner.entry.name.clone();
    owner
        .connection
        .send(&Message::MovePath { legs })
        .map_err(|e| CtlError::refused(format!("{e}")))?;
    let started = Instant::now();
    let mut moving = false;
    while started.elapsed() < LONGEST {
        let _ = owner.connection.send(&Message::JogKeep);
        let until = Instant::now() + KEEP;
        while let Some(frame) = owner
            .connection
            .try_recv(until)
            .map_err(|e| CtlError::refused(format!("{who}: {e}")))?
        {
            match frame {
                Frame::Core(Message::Error { code, message }) => {
                    return Err(match code {
                        ErrorCode::WrongState
                        | ErrorCode::HomeRequired
                        | ErrorCode::OutsideTravel => {
                            CtlError::refused(format!("{who}: {message}"))
                        }
                        other => refusal(other, &who, &owner.connection.greeting.version),
                    });
                }
                Frame::Core(Message::Status { state, detail, .. }) => {
                    if state == State::Jogging {
                        moving = true;
                    } else if moving {
                        return detail
                            .map_or(Ok(()), |d| Err(CtlError::refused(format!("{who}: {d}"))));
                    }
                }
                _ => {}
            }
        }
    }
    let _ = owner.connection.send(&Message::JogStop);
    Err(CtlError::refused(format!("{who}: the move did not end")))
}

fn go(
    owner: &mut Owner,
    key: PointKey,
    raise: Option<f64>,
    lower: bool,
) -> Result<(String, Option<CtlError>), CtlError> {
    let points = read(owner)?;
    let table = settings(owner)?;
    let laser = table
        .get(&SettingKey::of(32))
        .is_some_and(|t| t.to_string().trim() != "0");
    let head = match (laser, raise) {
        (true, _) => Head::Laser,
        // The second step needs no Change height: it only lowers Z.
        (false, None) if lower => Head::Mill {
            raise_to: Millimetres(0.0),
            top: Some(Millimetres(0.0)),
        },
        (false, Some(mm)) => Head::Mill {
            raise_to: Millimetres(mm),
            top: Some(Millimetres(0.0)),
        },
        (false, None) => {
            return Err(usage(
                "points go needs --raise <mm> (the Change height) unless the controller is in laser mode",
            ));
        }
    };
    let at = position(owner)?;
    let target = GoTarget::Row(key);
    let rates = rates(&table);
    let legs = if lower {
        lower_legs(target, &points, at, head, rates)
            .map_err(|e| CtlError::refused(e.to_string()))?
    } else {
        go_legs(target, &points, at, head, rates).map_err(|e| CtlError::refused(e.to_string()))?
    };
    run_path(owner, legs)?;
    Ok((
        format!("{key}: {}\n", if lower { "lowered" } else { "went there" }),
        None,
    ))
}

/// `points <verb>`.
///
/// # Errors
/// The failure or the connector's refusal in words.
pub fn points(
    ctx: &mut Context,
    connector: Option<&str>,
    machine: Option<&str>,
    verb: &PointsVerb,
) -> Result<(String, Option<CtlError>), CtlError> {
    let mut owner = connect::machine_owner(ctx, connector, machine)?;
    match verb {
        PointsVerb::List => Ok((list_text(&read(&mut owner)?), None)),
        PointsVerb::Set { key, how } => write(&mut owner, *key, *how),
        PointsVerb::Active(key) => write(&mut owner, *key, PointSet::Activate),
        PointsVerb::Clear => write(&mut owner, PointKey::G92, PointSet::Clear),
        PointsVerb::Go { key, raise, lower } => go(&mut owner, *key, *raise, *lower),
    }
}
