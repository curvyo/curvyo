//! Deleted built-in machines and the Add machine pick of predefined machines (`specs/0171`
//! criteria 1 to 5, ADR 0101): a built-in the maker deletes joins a set that only grows, and
//! Add machine copies any predefined machine, hidden or not, as an own machine.

use curvyo_laser_core::{
    Connection, GENERIC_LASER_ID, LibraryWrite, MachineProfile, new_record_id,
};
use curvyo_library_core::{HiddenError, read_hidden, write_hidden};
use serde_json::{Value, json};

use super::super::Session;
use super::{Family, cnc_line2, family_key, first_area_line, laser_line2};

/// A predefined machine of any family, as the pick offers it.
#[derive(Clone)]
pub(super) enum Predefined {
    Laser(MachineProfile),
    Plotter(curvyo_cutter_core::CutterProfile),
    Embroidery(curvyo_embroidery_core::EmbroideryProfile),
    Cnc(curvyo_cnc_core::CncProfile),
}

impl Predefined {
    fn name(&self) -> &str {
        match self {
            Self::Laser(p) => &p.values.name,
            Self::Plotter(p) => &p.values.name,
            Self::Embroidery(p) => &p.values.name,
            Self::Cnc(p) => &p.values.name,
        }
    }

    fn line2(&self) -> String {
        match self {
            Self::Laser(p) => laser_line2(p),
            Self::Plotter(p) => format!(
                "{} · {}",
                first_area_line(&p.values.work_areas),
                p.values.output_format.label()
            ),
            Self::Embroidery(p) => format!(
                "{} · {}",
                first_area_line(&p.values.work_areas),
                p.values.output_format.label()
            ),
            Self::Cnc(p) => cnc_line2(p),
        }
    }

    /// The Blank machine of `family` under `name`.
    pub(super) fn blank(family: Family, name: String) -> Option<Self> {
        let id = blank_id(family);
        let mut list = predefined_of(family).into_iter();
        let (_, blank) = list.find(|(of, _)| *of == id)?;
        Some(blank.own(String::new(), name, 0))
    }

    /// The machine with the link to its connector; an embroidery machine has none.
    pub(super) fn connected(mut self, connection: Connection) -> Self {
        match &mut self {
            Self::Laser(p) => p.connection = connection,
            Self::Plotter(p) => p.values.connection = connection,
            Self::Cnc(p) => p.values.connection = connection,
            Self::Embroidery(_) => {}
        }
        self
    }

    /// The same machine as an own record: `id`, `name` and `modified` replaced.
    fn own(mut self, id: String, name: String, modified: i64) -> Self {
        match &mut self {
            Self::Laser(p) => {
                p.id = id;
                p.values.name = name;
                p.modified = modified;
            }
            Self::Plotter(p) => {
                p.id = id;
                p.values.name = name;
                p.modified = modified;
            }
            Self::Embroidery(p) => {
                p.id = id;
                p.values.name = name;
                p.modified = modified;
            }
            Self::Cnc(p) => {
                p.id = id;
                p.values.name = name;
                p.modified = modified;
            }
        }
        self
    }
}

/// The id of a family's Blank machine in the pick.
fn blank_id(family: Family) -> String {
    format!("blank-{}", family_key(family))
}

/// The predefined machines of `family` in pick order: the built-ins, then the Blank machine.
fn predefined_of(family: Family) -> Vec<(String, Predefined)> {
    let blank_name = format!("{} machine", family.word());
    let (mut list, default): (Vec<(String, Predefined)>, Predefined) = match family {
        Family::Laser => (
            vec![(
                GENERIC_LASER_ID.to_owned(),
                Predefined::Laser(MachineProfile::generic_laser()),
            )],
            Predefined::Laser(MachineProfile::generic_laser()),
        ),
        Family::Plotter => (
            curvyo_cutter_core::BUILTINS
                .iter()
                .map(|b| (b.id.to_owned(), Predefined::Plotter(b.profile())))
                .collect(),
            Predefined::Plotter(curvyo_cutter_core::DEFAULT_BUILTIN.profile()),
        ),
        Family::Embroidery => (
            curvyo_embroidery_core::BUILTINS
                .iter()
                .map(|b| (b.id.to_owned(), Predefined::Embroidery(b.profile())))
                .collect(),
            Predefined::Embroidery(curvyo_embroidery_core::DEFAULT_BUILTIN.profile()),
        ),
        Family::Cnc => (
            curvyo_cnc_core::BUILTINS
                .iter()
                .map(|b| (b.id.to_owned(), Predefined::Cnc(b.profile())))
                .collect(),
            Predefined::Cnc(curvyo_cnc_core::DEFAULT_BUILTIN.profile()),
        ),
    };
    let id = blank_id(family);
    list.push((id.clone(), default.own(id, blank_name, 0)));
    list
}

impl Session {
    /// Reads `machines-hidden.json` (ADR 0101 decision 2): the ids join the set already held. A
    /// damaged file reads as empty; a newer one reads as empty and is never written.
    pub fn load_hidden_machines(&mut self, text: &str) {
        let machine = &mut self.manufacturing.machine;
        match read_hidden(text) {
            Ok(ids) => machine.hidden.extend(ids),
            Err(HiddenError::Newer) => machine.hidden_newer = true,
            Err(HiddenError::Damaged) => {}
        }
        let laser_hidden = machine.hidden.contains(GENERIC_LASER_ID);
        machine.profiles.set_builtin_hidden(laser_hidden);
    }

    /// Whether `id` names a built-in machine of any family that the maker has not deleted.
    fn is_listed_builtin(&self, id: &str) -> bool {
        !self.manufacturing.machine.hidden.contains(id)
            && (id == GENERIC_LASER_ID
                || curvyo_cutter_core::builtin(id).is_some()
                || curvyo_embroidery_core::builtin(id).is_some()
                || curvyo_cnc_core::builtin(id).is_some())
    }

    /// Deletes a built-in machine for good (ADR 0101 decision 1): the id joins the hidden set.
    /// It is no undo step; pages keep their copy. Whether `id` was a listed built-in.
    pub(super) fn hide_builtin_machine(&mut self, id: &str) -> bool {
        if !self.is_listed_builtin(id) {
            return false;
        }
        let machine = &mut self.manufacturing.machine;
        machine.hidden.insert(id.to_owned());
        if id == GENERIC_LASER_ID {
            machine.profiles.set_builtin_hidden(true);
        }
        if !machine.hidden_newer {
            let text = write_hidden(&machine.hidden);
            machine.push_hidden_write(text);
        }
        true
    }

    /// The predefined machines Add machine offers, grouped by kind, the active page's kind first
    /// (criterion 1): `[{family, word, rows: [{id, name, detail}]}]`.
    #[must_use]
    pub fn predefined_machines_json(&self) -> String {
        let first = self
            .active_output_page()
            .and_then(|active| Family::of_process(&active.process));
        let mut families: Vec<Family> = Family::ALL
            .into_iter()
            .filter(|f| self.process_enabled(f.process()))
            .collect();
        families.sort_by_key(|f| Some(*f) != first);
        let groups: Vec<Value> = families
            .into_iter()
            .map(|family| {
                let rows: Vec<Value> = predefined_of(family)
                    .iter()
                    .map(|(id, machine)| {
                        let blank = *id == blank_id(family);
                        json!({
                            "id": id,
                            "name": if blank {
                                "Blank machine".to_owned()
                            } else {
                                machine.name().to_owned()
                            },
                            "detail": if blank { "Default numbers".to_owned() } else { machine.line2() },
                        })
                    })
                    .collect();
                json!({ "family": family_key(family), "word": family.word(), "process": family.process(), "rows": rows })
            })
            .collect();
        Value::Array(groups).to_string()
    }

    /// Add machine with the predefined machine `predefined` (criterion 1): its copy as the
    /// maker's own machine under a new id, "`name` 2" when the name is taken, in one step "Add
    /// machine" (an own machine's delete is an undo step, the hide of a built-in is none). The
    /// new id.
    pub fn add_machine(
        &mut self,
        predefined: &str,
        random: [u8; 16],
        now_ms: i64,
    ) -> Option<String> {
        let (family, machine) = Family::ALL.into_iter().find_map(|family| {
            predefined_of(family)
                .into_iter()
                .find(|(id, _)| id == predefined)
                .map(|(_, machine)| (family, machine))
        })?;
        let (id, own) = self.new_own_machine(family, machine, random, now_ms)?;
        self.machine_step(curvyo_document_core::MachineStep::Add, None, |this| {
            this.store_machine(own);
        });
        Some(id)
    }

    /// `machine` as the maker's own machine of `family` under a new id: "`name` 2" when the name
    /// is taken. It makes no step and stores nothing; the id and the machine.
    pub(super) fn new_own_machine(
        &self,
        family: Family,
        machine: Predefined,
        random: [u8; 16],
        now_ms: i64,
    ) -> Option<(String, Predefined)> {
        let taken: Vec<String> = self
            .machine_rows(family)
            .into_iter()
            .map(|row| row.name)
            .collect();
        let base = machine.name().to_owned();
        let name = (1_u32..=u32::MAX)
            .map(|n| {
                if n == 1 {
                    base.clone()
                } else {
                    format!("{base} {n}")
                }
            })
            .find(|candidate| !taken.contains(candidate))?;
        let id = new_record_id(random);
        let own = machine.own(id.clone(), name, now_ms);
        Some((id, own))
    }

    /// Puts the machine `own` into its family's library and queues the write.
    pub(super) fn store_machine(&mut self, own: Predefined) {
        let write = match own {
            Predefined::Laser(p) => self.manufacturing.machine.profiles.add(p),
            Predefined::Plotter(p) => {
                let text = curvyo_cutter_core::write_record(&p);
                let id = p.id.clone();
                self.manufacturing.plotter.put(p);
                Some(LibraryWrite::Write { id, text })
            }
            Predefined::Embroidery(p) => {
                let text = curvyo_embroidery_core::write_record(&p);
                let id = p.id.clone();
                self.manufacturing.embroidery.put(p);
                Some(LibraryWrite::Write { id, text })
            }
            Predefined::Cnc(p) => {
                let text = crate::session::cnc::write_record(&p);
                let id = p.id.clone();
                self.manufacturing.cnc.put(p);
                Some(LibraryWrite::Write { id, text })
            }
        };
        if let Some(write) = write {
            self.manufacturing.machine.queue(write);
        }
    }
}
