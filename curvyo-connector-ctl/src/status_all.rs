//! `status` of a connector with several machines: one block for each, or the one line that says
//! there is none (`specs/0177` criteria 22 and 33).

use curvyo_connector_core::{MachineSummary, State};

use crate::jobs::{Seen, state_words};
use crate::texts::{labelled, number};

/// The `State:` words of a listed machine. The list does not say who asked for a waiting start.
fn state_of(machine: &MachineSummary) -> String {
    if machine.state == State::AwaitingLocalStart {
        return "Waiting for a start".to_owned();
    }
    state_words(&Seen {
        state: machine.state,
        job: machine.job.as_ref(),
        alarm: machine.alarm.as_deref(),
        requested_by: None,
        job_name: machine.job_name.as_deref().unwrap_or("the job"),
        sent_by: None,
        frame_id: None,
    })
}

fn block(machine: &MachineSummary) -> String {
    let mut rows = vec![
        ("Machine", machine.name.clone()),
        ("Id", machine.id.to_string()),
        (
            "Kind",
            format!("{} ({})", machine.machine_kind().word(), machine.kind),
        ),
    ];
    if machine.fixed {
        rows.push(("Fixed", "yes".to_owned()));
    }
    rows.push(("State", state_of(machine)));
    if let Some(cause) = &machine.detail {
        rows.push(("Cause", cause.clone()));
    }
    if let Some(job) = &machine.job {
        let name = machine.job_name.as_deref().unwrap_or("the job");
        rows.push(("Job", format!("{name}, {} lines", number(job.lines))));
    }
    if machine.waiting > 0 {
        rows.push(("Waiting", number(machine.waiting)));
    }
    labelled(&rows)
}

/// The connector's rows, then every machine of its list.
pub(crate) fn text(connector: &[(&str, String)], machines: &[MachineSummary]) -> String {
    let mut text = labelled(connector);
    if machines.is_empty() {
        text.push_str("\nNo machine on this connector\n");
    }
    for machine in machines {
        text.push('\n');
        text.push_str(&block(machine));
    }
    text
}

#[cfg(test)]
mod tests {
    use curvyo_connector_core::{Message, decode};

    use super::*;

    const FIXTURES: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../curvyo-connector-core/tests/fixtures/messages"
    );

    fn listed(fixture: &str) -> Vec<MachineSummary> {
        let path = std::path::Path::new(FIXTURES).join(fixture);
        let text = std::fs::read_to_string(path).unwrap();
        match decode(&text).unwrap() {
            Message::Machines { machines } => machines,
            other => panic!("{other:?}"),
        }
    }

    /// Criteria 22 and 33: the golden output of two machines and of none.
    #[test]
    fn c33_status_prints_every_machine_of_the_list() {
        let head = [("Connector", "workshop-pi, belongs to Marc".to_owned())];
        assert_eq!(
            text(&head, &listed("machines_two.json")),
            include_str!("../tests/fixtures/status_all_machines.txt")
        );
        assert_eq!(
            text(&head, &listed("machines_none.json")),
            "Connector: workshop-pi, belongs to Marc\n\nNo machine on this connector\n"
        );
    }
}
