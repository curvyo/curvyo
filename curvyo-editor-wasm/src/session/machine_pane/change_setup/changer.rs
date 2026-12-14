//! The tool changer's part of the Set up steps' draft (`specs/3q0n` slice 9, S9-C22, `ux-notes.md`
//! 13.9).

use curvyo_cnc_core::DrawbarDwellS;
use curvyo_cnc_core::{
    ChangerError, ChangerPath, ChangerSetup, DEFAULT_SPIN_DOWN_S, Drawbar, DrawbarWord,
    MachineTravel, MachineXy, MachineZ, Pocket, ProbeFeedMmMin, Sensor, SpinDownS, read_changer,
    write_changer,
};
use curvyo_document_core::Length;
use serde::{Deserialize, Serialize};

use super::{Draft, Refusal, field_of, xy};
use crate::session::Session;

/// The scenario word of the changer beside the four of slice 7.
pub(super) const CHANGER: &str = "changer";

/// The dwell the drawbar's field starts with (UX 13.9: "M8, 1.5 s").
const DEFAULT_DWELL_S: f64 = 1.5;

/// One magazine pocket as the panel sends it: whole, never half a pocket.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PocketDraft {
    tool: u32,
    at: [f64; 2],
    pick_z: f64,
}

impl Draft {
    pub(super) fn is_changer(&self) -> bool {
        self.scenario.as_deref() == Some(CHANGER)
    }

    /// Whether the panel answered the field a refusal names.
    pub(super) fn answered(&self, field: &str) -> bool {
        match field {
            "safe_z" => self.safe_z.is_some(),
            "change_at" => self.change_at.is_some(),
            "at" => self.at.is_some(),
            "top" => self.top.is_some(),
            "pockets" => self.pockets.is_some(),
            _ => self.max.is_some(),
        }
    }

    /// The draft a stored changer reads as.
    pub(super) fn of_changer(c: &ChangerSetup) -> Self {
        let pair = |p: MachineXy| [p.x(), p.y()];
        Self {
            scenario: Some(CHANGER.to_owned()),
            safe_z: Some(c.safe_z.get()),
            at: Some(pair(c.sensor.at)),
            top: Some(c.sensor.top.get()),
            feed: Some(c.probe_feed.get()),
            max: Some(c.max_probe_travel.as_mm()),
            path: Some(curvyo_cnc_core::path_key(c.path).to_owned()),
            drawbar: Some(c.drawbar.word.word().to_owned()),
            dwell: Some(c.drawbar.dwell.get()),
            pockets: Some(
                c.pockets
                    .iter()
                    .map(|p| PocketDraft {
                        tool: p.tool,
                        at: pair(p.at),
                        pick_z: p.pick_z.get(),
                    })
                    .collect(),
            ),
            route: Some(c.route.iter().copied().map(pair).collect()),
            ..Self::default()
        }
    }

    /// The changer the draft is, `Err` with the field that is not answered or does not read.
    pub(super) fn changer(&self) -> Result<ChangerSetup, &'static str> {
        let path = match self.path.as_deref() {
            Some("written") => ChangerPath::Written,
            Some("controller_macro") => ChangerPath::ControllerMacro,
            _ => return Err("path"),
        };
        let word = match self.drawbar.as_deref() {
            Some("M7") => DrawbarWord::Mist,
            Some("M8") => DrawbarWord::Flood,
            _ => return Err("drawbar"),
        };
        let pockets = self
            .pockets
            .as_ref()
            .ok_or("pockets")?
            .iter()
            .map(|p| {
                Some(Pocket {
                    tool: p.tool,
                    at: xy(p.at)?,
                    pick_z: MachineZ::new(p.pick_z)?,
                })
            })
            .collect::<Option<Vec<_>>>()
            .ok_or("pockets")?;
        let route = self
            .route
            .iter()
            .flatten()
            .map(|p| xy(*p))
            .collect::<Option<Vec<_>>>()
            .ok_or("route")?;
        Ok(ChangerSetup {
            path,
            pockets,
            drawbar: Drawbar {
                word,
                dwell: self.dwell.and_then(DrawbarDwellS::new).ok_or("dwell")?,
            },
            sensor: Sensor {
                at: self.at.and_then(xy).ok_or("at")?,
                top: self.top.and_then(MachineZ::new).ok_or("top")?,
            },
            safe_z: self.safe_z.and_then(MachineZ::new).ok_or("safe_z")?,
            spin_down: SpinDownS::new(DEFAULT_SPIN_DOWN_S).ok_or("spin_down")?,
            probe_feed: self.feed.and_then(ProbeFeedMmMin::new).ok_or("feed")?,
            max_probe_travel: self.max.map(Length::from_mm).ok_or("max")?,
            route,
        })
    }

    /// The changer draft with a harmless value in each field that is not answered, so the check
    /// can run on the fields that are.
    fn changer_filled(&self, travel: &MachineTravel) -> Self {
        let mut d = self.filled(travel);
        d.path.get_or_insert_with(|| "written".to_owned());
        d.drawbar.get_or_insert_with(|| "M8".to_owned());
        d.dwell.get_or_insert(DEFAULT_DWELL_S);
        d.pockets.get_or_insert_with(Vec::new);
        d
    }

    /// The first refusal of an answered field of the changer.
    pub(super) fn changer_refusal(&self, travel: &MachineTravel) -> Option<Refusal> {
        if self.dwell.is_some_and(|s| DrawbarDwellS::new(s).is_none()) {
            return Some(Refusal {
                field: "dwell",
                message: "Dwell is 0 to 10 s.".to_owned(),
            });
        }
        let error = self
            .changer_filled(travel)
            .changer()
            .ok()?
            .check(travel)
            .err()?;
        let field = match &error {
            ChangerError::Setup(e) => field_of(e)?,
            ChangerError::NoPocket { .. } => return None,
            _ => "pockets",
        };
        self.answered(field).then(|| Refusal {
            field,
            message: error.to_string(),
        })
    }
}

impl Session {
    /// Writes the changer of `draft` into the machine record, once, with the checks of S9-C1;
    /// the words of the first thing missing or refused, empty when it was stored.
    pub(super) fn store_changer(
        &mut self,
        id: &str,
        draft: &Draft,
        travel: &MachineTravel,
        now_ms: i64,
    ) -> String {
        // The probe's feed and distance take the safe guesses of "I don't know" (UX 11.10).
        let Ok(changer) = draft.guessed(travel).changer() else {
            return "Not everything answered.".to_owned();
        };
        if changer.pockets.is_empty() {
            return "Add a pocket first.".to_owned();
        }
        if let Err(error) = changer.check(travel) {
            return error.to_string();
        }
        let text = write_changer(&changer).to_string();
        self.store_changer_text(id, &text, now_ms)
    }

    fn store_changer_text(&mut self, id: &str, text: &str, now_ms: i64) -> String {
        match self.edit_machine_record(id, "changer", text, now_ms) {
            Ok(_) => {
                self.follow_machine();
                String::new()
            }
            Err(message) if message.is_empty() => "This machine cannot be changed.".to_owned(),
            Err(message) => message,
        }
    }

    /// Drops the changer of profile `id`: a slice 7 scenario stored after it would not be used
    /// while the changer stays.
    pub(super) fn clear_changer(&mut self, id: &str, now_ms: i64) {
        if self
            .cnc_profile(id)
            .is_some_and(|p| p.values.changer.is_some())
        {
            let _ = self.edit_machine_record(id, "changer", "null", now_ms);
        }
    }
}

/// The changer a stored text holds, for the record's key `changer`; `None` for `null`.
pub(in crate::session) fn read_changer_text(text: &str) -> Result<Option<ChangerSetup>, ()> {
    let value: serde_json::Value = serde_json::from_str(text).map_err(|_| ())?;
    if value.is_null() {
        return Ok(None);
    }
    read_changer(&value).map(Some).ok_or(())
}
