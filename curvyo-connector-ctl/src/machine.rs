//! Which machine of a connector a command acts on: the one `--machine` names by name or id, else
//! the only one (`specs/0177` criteria 4, 32, 33).

use curvyo_connector_core::{MachineId, MachineSummary};

use crate::error::CtlError;

/// The candidates of a refusal, by name.
fn names(machines: &[MachineSummary]) -> String {
    let names: Vec<&str> = machines.iter().map(|m| m.name.as_str()).collect();
    names.join(", ")
}

/// The machines `wanted` means: the one with that id, else those with that name, without regard
/// to case as the connector compares names.
fn matching<'a>(machines: &'a [MachineSummary], wanted: &str) -> Vec<&'a MachineSummary> {
    // A bare run of 32 hex digits is a legal name: only the written form of an id names by id.
    let id = MachineId::has_id_form(wanted)
        .then(|| wanted.parse::<MachineId>().ok())
        .flatten();
    if let Some(found) = machines.iter().find(|m| Some(m.id) == id) {
        return vec![found];
    }
    let name = wanted.to_lowercase();
    machines
        .iter()
        .filter(|m| m.name.to_lowercase() == name)
        .collect()
}

/// The machine of `machines` the command means.
///
/// # Errors
/// A connector without machines; several and none named; a name that is none's or two machines'.
pub fn choose(machines: &[MachineSummary], wanted: Option<&str>) -> Result<MachineId, CtlError> {
    if machines.is_empty() {
        return Err(CtlError::refused("No machine on this connector"));
    }
    let Some(wanted) = wanted else {
        return match machines {
            [only] => Ok(only.id),
            _ => Err(CtlError::usage(format!(
                "Name a machine with --machine: {}",
                names(machines)
            ))),
        };
    };
    match matching(machines, wanted).as_slice() {
        [one] => Ok(one.id),
        [] => Err(CtlError::usage(format!(
            "no machine is called {wanted}; the machines: {}",
            names(machines)
        ))),
        several => {
            let both: Vec<String> = several
                .iter()
                .map(|m| format!("{} ({})", m.name, m.id))
                .collect();
            Err(CtlError::usage(format!(
                "more than one machine is called {wanted}: {}",
                both.join(", ")
            )))
        }
    }
}

#[cfg(test)]
mod tests {
    use curvyo_connector_core::State;

    use super::*;

    fn summary(n: u128, name: &str) -> MachineSummary {
        MachineSummary {
            id: MachineId::new(curvyo_connector_core::Uuid::from_u128(n)),
            name: name.into(),
            kind: "fake".into(),
            spindle: false,
            fixed: false,
            controller: None,
            formats: None,
            frame: None,
            jobs_head: None,
            state: State::Idle,
            alarm: None,
            detail: None,
            job: None,
            job_name: None,
            waiting: 0,
        }
    }

    fn words(machines: &[MachineSummary], wanted: Option<&str>) -> String {
        choose(machines, wanted).unwrap_err().to_string()
    }

    /// Criterion 32: by name or id; a name of none or of two names the candidates.
    #[test]
    fn c32_a_machine_is_chosen_by_name_or_id_or_refused_with_the_candidates() {
        let two = [summary(1, "Laser"), summary(2, "Router")];
        assert_eq!(choose(&two, Some("router")).unwrap(), two[1].id);
        let id = two[0].id.to_string();
        assert_eq!(choose(&two, Some(&id)).unwrap(), two[0].id);
        assert_eq!(choose(&two[..1], None).unwrap(), two[0].id);
        assert_eq!(
            words(&two, None),
            "Name a machine with --machine: Laser, Router"
        );
        assert_eq!(
            words(&two, Some("Mill")),
            "no machine is called Mill; the machines: Laser, Router"
        );
        // An id of 32 bare digits is a name, not an id.
        let bare = id.replace('-', "");
        assert!(words(&two, Some(&bare)).starts_with("no machine is called"));
        // No configuration makes two of one name; a list that has them is not guessed.
        let twins = [summary(1, "Laser"), summary(2, "laser")];
        let refused = words(&twins, Some("LASER"));
        assert!(
            refused.starts_with("more than one machine is called LASER: Laser ("),
            "{refused}"
        );
        assert_eq!(words(&[], None), "No machine on this connector");
    }
}
