//! The job commands (A13, A14, A34; UX notes 4.5 to 4.8): `status`, `confirm-start`, `stop`,
//! `unlock` and `jobs`, in the owner app's words.

use curvyo_connector_core::{
    ConnectorMode, JobResult, LogName, Message, Progress, State, Uuid, other_kind_rows,
};

use crate::connect::{self, Owner, client_error};
use crate::context::Context;
use crate::error::CtlError;
use crate::status_all;
use crate::texts::{columns, duration, labelled, log_time, number};

/// What a waiting frame is called where a job's name would stand.
const FRAME_NAME: &str = "Frame";

/// The parts of a `Status` the commands read.
pub(crate) struct Seen<'a> {
    pub(crate) state: State,
    pub(crate) job: Option<&'a Progress>,
    pub(crate) alarm: Option<&'a str>,
    pub(crate) requested_by: Option<&'a str>,
    pub(crate) job_name: &'a str,
    pub(crate) sent_by: Option<&'a str>,
    /// The frame that runs or waits (`specs/0118` 2b).
    pub(crate) frame_id: Option<Uuid>,
}

fn seen(status: &Message) -> Option<Seen<'_>> {
    match status {
        Message::Status {
            state,
            job,
            alarm,
            requested_by,
            job_name,
            sent_by,
            frame_id,
            ..
        } => Some(Seen {
            state: *state,
            job: job.as_ref(),
            alarm: alarm.as_deref(),
            requested_by: requested_by.as_deref(),
            job_name: job_name.as_deref().unwrap_or("the job"),
            sent_by: sent_by.as_deref(),
            frame_id: *frame_id,
        }),
        _ => None,
    }
}

/// The `State:` words (UX notes 4.5).
pub(crate) fn state_words(s: &Seen<'_>) -> String {
    let line = s.job.map_or(0, |j| j.line);
    let lines = s.job.map_or(0, |j| j.lines);
    let elapsed = s.job.map_or(0, |j| j.elapsed_ms);
    match s.state {
        State::NoController => "No controller".to_owned(),
        State::Idle => "Idle".to_owned(),
        State::Receiving => format!("Receiving {}", s.job_name),
        State::Ready => "Ready".to_owned(),
        State::AwaitingLocalStart => match s.requested_by {
            Some(member) if line > 0 => {
                format!("Resume requested by {member} at line {}", number(line))
            }
            Some(member) if s.frame_id.is_some() => format!("Frame requested by {member}"),
            Some(member) if s.job.is_none() => format!("Home requested by {member}"),
            Some(member) => format!("Start requested by {member}"),
            None => "Waiting for the start at the machine".to_owned(),
        },
        State::Homing => "Homing".to_owned(),
        State::Jogging => "Jogging".to_owned(),
        State::Framing => "Framing".to_owned(),
        State::Focusing => "Focus point".to_owned(),
        State::Pulsing => "Pulse".to_owned(),
        State::Running => format!(
            "Running, line {} / {}, {}",
            number(line),
            number(lines),
            duration(elapsed)
        ),
        State::Paused => format!("Paused at line {}, {}", number(line), duration(elapsed)),
        State::Done {
            result: JobResult::Completed,
        } => format!("Completed, {} lines", number(lines)),
        State::Done {
            result: JobResult::Stopped,
        } => format!("Stopped at line {}", number(line)),
        State::Done {
            result: JobResult::Failed,
        } => format!("Failed at line {}", number(line)),
        State::Alarm => format!("Alarm: {}", s.alarm.unwrap_or_default()),
    }
}

/// The attached controller and where it is plugged in. The list of machines names no port
/// (`specs/0177` criterion 22), so an owner reads it from the configuration; who may not is not
/// told.
fn controller_words(owner: &mut Owner) -> String {
    let Some(info) = owner.connection.greeting.controller.clone() else {
        return "No controller".to_owned();
    };
    let id = owner.connection.listed_machine().map(|m| m.id);
    let config = match connect::call(
        &mut owner.connection,
        &Message::GetConfig,
        &owner.entry.name,
    ) {
        Ok(Message::Config { config }) => Some(config),
        _ => None,
    };
    let place = config
        .as_ref()
        .and_then(|c| id.and_then(|id| c.machine(id)).or_else(|| c.sole_machine()))
        .and_then(|m| other_kind_rows(&m.controller).into_iter().nth(1));
    match place {
        Some((_, place)) => format!("{} on {place}", info.name),
        None => info.name,
    }
}

fn status_of<'a>(status: &'a Message, who: &str) -> Result<Seen<'a>, CtlError> {
    seen(status).ok_or_else(|| CtlError::refused(format!("{who} sent no status")))
}

/// `status`: the named or only machine; every machine of a connector with several (`specs/0177`
/// criterion 33).
///
/// # Errors
/// The failure in words.
pub fn status(
    ctx: &mut Context,
    name: Option<&str>,
    machine: Option<&str>,
) -> Result<String, CtlError> {
    let mut owner = connect::owner(ctx, name)?;
    // Each absent when the connector is in no cloud (`specs/yccg-cloud` criterion 89).
    let cloud = crate::cloud::ask(&mut owner.connection);
    let greeting = &owner.connection.greeting;
    let connector = match &greeting.mode {
        Some(ConnectorMode::Configured { owner: Some(label) }) => {
            format!("{}, belongs to {label}", greeting.name)
        }
        _ => greeting.name.clone(),
    };
    let mut rows = vec![("Connector", connector)];
    rows.extend(cloud.as_ref().map(crate::cloud::rows).unwrap_or_default());
    if machine.is_none() && owner.connection.machines.len() != 1 {
        return Ok(status_all::text(&rows, &owner.connection.machines));
    }
    let answer = owner.pick(machine)?;
    let controller = controller_words(&mut owner);
    let s = status_of(&answer, &owner.entry.name)?;
    if owner.has_several() {
        rows.push(("Machine", owner.machine_name()));
    }
    rows.push(("Controller", controller));
    rows.push(("State", state_words(&s)));
    if let Some(job) = s.job {
        rows.push((
            "Job",
            format!("{}, {} lines", s.job_name, number(job.lines)),
        ));
        if let Some(sender) = s.sent_by {
            rows.push(("Sent by", sender.to_owned()));
        }
    }
    Ok(labelled(&rows))
}

/// Sends `message` and waits for the state to leave `before`.
fn command(
    owner: &mut Owner,
    message: &Message,
    before: State,
) -> Result<Option<Message>, CtlError> {
    let who = owner.entry.name.clone();
    owner
        .connection
        .command(message, before)
        .map_err(|e| match e {
            curvyo_connector_io::client::ClientError::Protocol(code) => {
                CtlError::refused(format!("{who} refused: {code}"))
            }
            other => client_error(other, &who, &who),
        })
}

/// `confirm-start [<connector>] [<job>]`: runs a waiting request at once, asks nothing (V8).
///
/// # Errors
/// "no start is waiting on <name>", "<name> waits for <a>, not <b>", or the failure in words.
pub fn confirm_start(
    ctx: &mut Context,
    machine: Option<&str>,
    positionals: &[String],
) -> Result<String, CtlError> {
    let known = ctx.known().list()?;
    let (connector, job) = match positionals {
        [connector, job] => (Some(connector.as_str()), Some(job.as_str())),
        [one] if known.iter().any(|k| &k.name == one) => (Some(one.as_str()), None),
        [one] => (None, Some(one.as_str())),
        _ => (None, None),
    };
    let mut owner = connect::owner(ctx, connector)?;
    let status = owner.pick(machine)?;
    let who = owner.entry.name.clone();
    let (waiting, requester) = {
        let s = status_of(&status, &who)?;
        match (s.state, s.requested_by, s.job) {
            // A member's frame waits without a job and names its own id (`specs/0118` 2b).
            (State::AwaitingLocalStart, Some(member), _) if s.frame_id.is_some() => {
                let frame = s.frame_id.unwrap_or_default();
                (Some((frame, 0, FRAME_NAME.to_owned())), member.to_owned())
            }
            (State::AwaitingLocalStart, Some(member), Some(progress)) => (
                Some((progress.job_id, progress.line, s.job_name.to_owned())),
                member.to_owned(),
            ),
            // A member's Home waits without a job (`specs/0118` 37).
            (State::AwaitingLocalStart, Some(member), None) => (None, member.to_owned()),
            _ => return Err(CtlError::refused(format!("no start is waiting on {who}"))),
        }
    };
    let Some((job_id, line, job_name)) = waiting else {
        if let Some(wanted) = job
            && wanted != "Home"
        {
            return Err(CtlError::refused(format!(
                "{who} waits for Home, not {wanted}"
            )));
        }
        command(&mut owner, &Message::Home, State::AwaitingLocalStart)?;
        return Ok(format!("Homing, requested by {requester}\n"));
    };
    if let Some(wanted) = job
        && wanted != job_name
    {
        return Err(CtlError::refused(format!(
            "{who} waits for {job_name}, not {wanted}"
        )));
    }
    command(
        &mut owner,
        &Message::Start { job_id },
        State::AwaitingLocalStart,
    )?;
    Ok(if job_name == FRAME_NAME {
        format!("Framing, requested by {requester}\n")
    } else if line > 0 {
        format!(
            "Resumed {job_name} at line {}, requested by {requester}\n",
            number(line)
        )
    } else {
        format!("Started {job_name}, requested by {requester}\n")
    })
}

/// `stop`: the safety command; "No job" is its goal state, exit 0 (V9).
///
/// # Errors
/// The failure in words.
pub fn stop(
    ctx: &mut Context,
    name: Option<&str>,
    machine: Option<&str>,
) -> Result<String, CtlError> {
    let mut owner = connect::owner(ctx, name)?;
    let status = owner.pick(machine)?;
    let (state, line, job_name, s_job_none, is_frame) = {
        let s = status_of(&status, &owner.entry.name)?;
        (
            s.state,
            s.job.map_or(0, |j| j.line),
            s.job_name.to_owned(),
            s.job.is_none(),
            s.frame_id.is_some(),
        )
    };
    let text = match state {
        State::Running | State::Paused => format!("Stopped {job_name} at line {}\n", number(line)),
        State::AwaitingLocalStart if line > 0 => {
            format!("Stopped {job_name} at line {}\n", number(line))
        }
        State::AwaitingLocalStart if is_frame => "Discarded Frame\n".to_owned(),
        State::AwaitingLocalStart if s_job_none => "Discarded Home\n".to_owned(),
        State::Receiving | State::Ready | State::AwaitingLocalStart | State::Homing => {
            format!("Discarded {job_name}\n")
        }
        State::Jogging => "Stopped the jog\n".to_owned(),
        State::Framing => "Stopped the frame\n".to_owned(),
        _ => return Ok("No job\n".to_owned()),
    };
    command(&mut owner, &Message::Stop, state)?;
    Ok(text)
}

/// `unlock`.
///
/// # Errors
/// The failure in words.
pub fn unlock(
    ctx: &mut Context,
    name: Option<&str>,
    machine: Option<&str>,
) -> Result<String, CtlError> {
    let mut owner = connect::owner(ctx, name)?;
    let status = owner.pick(machine)?;
    if status_of(&status, &owner.entry.name)?.state != State::Alarm {
        return Ok("No alarm\n".to_owned());
    }
    let who = owner.entry.name.clone();
    connect::call(&mut owner.connection, &Message::Unlock, &who)?;
    Ok("Alarm cleared\n".to_owned())
}

/// The raw last lines of a log of the connector `owner` speaks to.
pub(crate) fn log_lines(
    owner: &mut Owner,
    log: LogName,
    last: u32,
) -> Result<Vec<String>, CtlError> {
    let who = owner.entry.name.clone();
    match connect::call(&mut owner.connection, &Message::GetLog { log, last }, &who)? {
        Message::LogLines { lines, .. } => Ok(lines),
        other => Err(CtlError::refused(format!("{who} refused: {other:?}"))),
    }
}

/// `jobs`: time, job, sender, starter (the confirming owner when there is one), result.
///
/// # Errors
/// The failure in words.
pub fn jobs(
    ctx: &mut Context,
    name: Option<&str>,
    machine: Option<&str>,
    last: u32,
) -> Result<String, CtlError> {
    let mut owner = connect::machine_owner(ctx, name, machine)?;
    let lines = log_lines(&mut owner, LogName::Jobs, last)?;
    if lines.is_empty() {
        return Ok("No jobs\n".to_owned());
    }
    let rows: Vec<Vec<String>> = lines
        .iter()
        .map(|line| {
            let f: Vec<&str> = line.split('\t').collect();
            let field = |i: usize| f.get(i).copied().unwrap_or_default().to_owned();
            let started = if field(5).is_empty() {
                field(4)
            } else {
                field(5)
            };
            vec![log_time(&field(0)), field(1), field(3), started, field(2)]
        })
        .collect();
    Ok(columns(
        &["Time (UTC)", "Job", "Sent by", "Started by", "Result"],
        &rows,
    ))
}
