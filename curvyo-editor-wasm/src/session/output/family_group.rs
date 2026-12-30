//! The output group and the play bar of a plotter, embroidery or CNC page in the laser's view
//! shape (ADR 0098 decision 3): machine line, checks, total, Export with the family's file type,
//! Send on CNC, and the play bar's axis and readout per family.

use curvyo_document_core::NodeId;
use curvyo_library_core::Family;
use serde_json::Value;

use super::super::Session;
use super::super::output_page::FamilyPage;
use super::play::PlayView;
use super::reference_marks::ReferenceMarksView;
use super::send::SendView;
use super::view_json::{
    CheckActionView, CheckTargetView, CheckView, ExportView, OutputGroupView, RunsLineView,
    TotalView,
};
use crate::session::machines::config_check;

/// The ids of a JSON list of node ids.
fn ids(value: &Value) -> Vec<NodeId> {
    serde_json::from_value(value.clone()).unwrap_or_default()
}

/// The count words of a check text ("3 items", "1 item"), the line's button, and the text before
/// and after them; the whole text before when there is no count.
fn split_count(text: &str) -> (String, String, String) {
    let words: Vec<&str> = text.split(' ').collect();
    for (at, pair) in words.windows(2).enumerate() {
        let item = pair[1].trim_end_matches(['.', ',', ':']);
        if pair[0].chars().all(|c| c.is_ascii_digit()) && (item == "item" || item == "items") {
            let before = words[..at].join(" ");
            let before = if before.is_empty() {
                before
            } else {
                format!("{before} ")
            };
            let button = format!("{} {item}", pair[0]);
            let after = text[before.len() + button.len()..].to_owned();
            return (before, button, after);
        }
    }
    (text.to_owned(), String::new(), String::new())
}

/// One family check as the laser's check line.
fn check(value: &Value) -> CheckView {
    let text = value["text"].as_str().unwrap_or_default().to_owned();
    let items = ids(&value["items"]);
    // `0161` criterion 110: "line 412" of a map warning moves the play slider to its move.
    if let Some(index) = value["move"].as_u64().and_then(|m| usize::try_from(m).ok())
        && let Some(at) = text.rfind("line ")
    {
        return CheckView {
            severity: "warn",
            before: text[..at].to_owned(),
            button: text[at..].to_owned(),
            after: String::new(),
            count: 1,
            target: CheckTargetView::Move { index },
            text,
            action: None,
        };
    }
    // `0161` UX 30.4: "Pocket 1, Floor cuts into ..." names its pass, the button to its row.
    if let Some((name, operation)) = value["pass"]["name"]
        .as_str()
        .zip(serde_json::from_value::<NodeId>(value["pass"]["operation"].clone()).ok())
        && let Some(at) = text.find(&format!(", {name}")).map(|at| at + 2)
    {
        return CheckView {
            severity: "warn",
            before: text[..at].to_owned(),
            button: name.to_owned(),
            after: text[at + name.len()..].to_owned(),
            count: 1,
            target: CheckTargetView::Operations {
                ids: vec![operation],
                focus: None,
            },
            text,
            action: None,
        };
    }
    let (before, button, after) = if items.is_empty() {
        (text.clone(), String::new(), String::new())
    } else {
        split_count(&text)
    };
    CheckView {
        severity: if value["severity"] == "block" {
            "block"
        } else {
            "warn"
        },
        count: items.len().max(1),
        target: if button.is_empty() {
            CheckTargetView::None
        } else {
            CheckTargetView::Items {
                ids: items,
                unfold: None,
            }
        },
        text,
        before,
        button,
        after,
        // `0160` criterion 189: "2 texts are not sewn yet." acts by Add Lettering.
        action: (value["action"] == "add_lettering").then(|| CheckActionView {
            label: "Add Lettering",
            operations: Vec::new(),
        }),
    }
}

/// The work line of a family total: "Runs 2 operations, 5 items.", the item count its button.
fn runs(text: &str) -> RunsLineView {
    let (before, button, after) = split_count(text);
    RunsLineView {
        text: text.to_owned(),
        before,
        button,
        after,
    }
}

/// The save dialog's file type and extension of `family`'s profile format.
const fn file_kind(family: &FamilyPage) -> (&'static str, &'static str) {
    match family {
        FamilyPage::Plotter(p) => (
            p.copy.values.output_format.label(),
            p.copy.values.output_format.extension(),
        ),
        FamilyPage::Embroidery(p) => (
            p.copy.values.output_format.file_type(),
            p.copy.values.output_format.extension(),
        ),
        FamilyPage::Cnc(p) => (
            p.copy.values.output_format.file_type(),
            p.copy.values.output_format.extension(),
        ),
    }
}

/// A mill page's Reference marks switch (`specs/x0k2-continue-job` criterion 39); the key is
/// absent on the other families and on a dialect that carries no marks.
fn mill_marks_row(view: &Value) -> Option<ReferenceMarksView> {
    let row = view["referenceMarks"].as_object()?;
    Some(ReferenceMarksView {
        on: row.get("on") == Some(&Value::Bool(true)),
        reason: row
            .get("reason")
            .and_then(Value::as_str)
            .and_then(curvyo_cnc_core::NoMarks::from_text)
            .map(curvyo_cnc_core::NoMarks::text),
        at: None,
    })
}

impl Session {
    /// The checks, the first block and Export's state with the cause of a config this Curvyo
    /// cannot read added (S1b-C23); Send is the connector's and stays as it is.
    fn with_config_cause(
        &self,
        family: &FamilyPage,
        mut checks: Vec<CheckView>,
        first_block: Option<String>,
        allowed: bool,
    ) -> (Vec<CheckView>, Option<String>, bool) {
        let cause = match family {
            FamilyPage::Cnc(page) => page
                .copy
                .id
                .as_deref()
                .and_then(|id| self.config_export_cause(id)),
            _ => None,
        };
        checks.extend(cause.map(config_check));
        (
            checks,
            first_block.or_else(|| cause.map(str::to_owned)),
            allowed && cause.is_none(),
        )
    }

    /// The output group of the family page `family`.
    pub(in crate::session) fn family_output_group(&self, family: &FamilyPage) -> OutputGroupView {
        let view = self.family_view(family).unwrap_or(Value::Null);
        let checks: Vec<CheckView> = view["checks"]
            .as_array()
            .map(|c| c.iter().map(check).collect())
            .unwrap_or_default();
        let first_block = checks
            .iter()
            .find(|c| c.severity == "block")
            .map(|c| c.text.clone());
        let (checks, first_block, allowed) =
            self.with_config_cause(family, checks, first_block, view["exportAllowed"] == true);
        let nothing = checks.iter().any(|c| c.text.starts_with("Nothing runs"));
        let total = &view["total"];
        let runs_text = total["runs"].as_str().unwrap_or_default();
        let lengths = [&total["lengths"], &total["stitches"]]
            .iter()
            .find_map(|v| v.as_str())
            .unwrap_or_default()
            .to_owned();
        let (file_type, extension) = file_kind(family);
        let manufacturing = family.manufacturing();
        let send = view["send"].as_object().map(|send| {
            // `specs/0159` criterion 95: the connector's kind as the cause (`ux-notes.md` 25.3);
            // then the pairing's, as on a laser page (`0125` S3).
            let spoken = send.get("cause").and_then(Value::as_str);
            let enabled = send.get("enabled") == Some(&Value::Bool(true));
            let link = self.family_link_cause().filter(|_| enabled);
            SendView {
                enabled: enabled && link.is_none(),
                cause: link.or(spoken.map(|_| "format_not_spoken")),
                text: spoken.map(str::to_owned),
                profile_id: send["profileId"].as_str().unwrap_or_default().to_owned(),
                address: send["address"].as_str().unwrap_or_default().to_owned(),
                family: match family {
                    FamilyPage::Plotter(_) => Family::Cutter,
                    FamilyPage::Embroidery(_) => Family::Embroidery,
                    FamilyPage::Cnc(_) => Family::Cnc,
                }
                .key(),
                starts: false,
                job: 0,
            }
        });
        OutputGroupView {
            machine: view["machineLine"].as_str().unwrap_or_default().to_owned(),
            start: None,
            reference_marks: mill_marks_row(&view),
            page_points: None,
            total: (!nothing).then(|| TotalView {
                time: total["time"].as_str().map(str::to_owned),
                runs: (!runs_text.is_empty()).then(|| runs(runs_text)),
                fixtures: None,
                lengths,
            }),
            checks,
            export: ExportView {
                enabled: allowed,
                tooltip: first_block,
                file_type: file_type.to_owned(),
                extension,
            },
            send,
            toolpath_view: self.toolpath_view_pressed(manufacturing),
            // `specs/0161` criteria 95, 98: a CNC page frames and jogs, the others only run jobs.
            frame: match family {
                FamilyPage::Cnc(page) => Some(self.cnc_frame_view(page)),
                _ => None,
            },
            controls: match family {
                FamilyPage::Cnc(_) => "cnc",
                _ => "job",
            },
            fabric: view["fabric"]["chosen"]["line"].as_str().map(str::to_owned),
            tools: serde_json::from_value(view["toolOrder"].clone())
                .ok()
                .flatten(),
            raise_over: view["workholding"]["raise"].as_bool(),
            you_rows: view["workholding"]["rows"]
                .as_array()
                .map(|rows| {
                    rows.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default(),
            trim_over: view["trimOver"].as_f64(),
            notes: view["notes"]
                .as_array()
                .map(|n| {
                    n.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default(),
        }
    }

    /// The play bar of the family page `family` while its Toolpath view is pressed: the stitch
    /// axis on embroidery, the planner's time on CNC, the time or path length on a plotter.
    pub(in crate::session) fn family_play_view(&self, family: &FamilyPage) -> Option<PlayView> {
        let view = self.family_view(family)?;
        let play = &view["play"];
        let position = play["position"].as_f64().unwrap_or(0.0);
        let length = play["length"].as_f64().unwrap_or(0.0);
        let mut readout = play["text"].as_str().unwrap_or_default().to_owned();
        if let Some(colour) = play["colourText"].as_str() {
            readout = format!("{readout} · {colour}");
        }
        let embroidery = matches!(family, FamilyPage::Embroidery(_));
        // A plan with no position yet shows its end, as the MVP's slider did.
        let fraction = if length > 0.0 {
            (position / length).clamp(0.0, 1.0)
        } else {
            0.0
        };
        Some(PlayView {
            fraction,
            playing: self.output.play.playing.is_some(),
            readout,
            enabled: length > 0.0,
            step: (embroidery && length > 0.0).then(|| 1.0 / length),
            colour: embroidery
                .then(|| play["colour"].as_str().map(str::to_owned))
                .flatten(),
            speed: embroidery.then_some(self.output.play.speed),
            // The workholding's count joins the tool line (`specs/3q0n` UX 17.2).
            tool_line: match (
                view["toolLine"].as_str().filter(|t| !t.is_empty()),
                view["workholding"]["line"].as_str(),
            ) {
                (Some(tool), Some(line)) => Some(format!("{tool} · {line}")),
                (None, Some(line)) => Some(line.to_owned()),
                (tool, None) => view["toolLine"].as_str().or(tool).map(str::to_owned),
            },
            material: view["material"]
                .as_object()
                .map(|m| super::play::MaterialView {
                    on: m.get("on") == Some(&Value::Bool(true)),
                    building: m.get("building") == Some(&Value::Bool(true)),
                    removed: m.get("removed").and_then(Value::as_str).map(str::to_owned),
                }),
        })
    }

    /// The fraction of the axis an embroidery page sews per millisecond at 1×: the machine's
    /// stitches per second over the stitch count; `None` on the other families.
    pub(in crate::session) fn family_play_rate(&self, family: &FamilyPage) -> Option<f64> {
        let FamilyPage::Embroidery(_) = family else {
            return None;
        };
        let view = self.family_view(family)?;
        let length = view["play"]["length"].as_f64().filter(|l| *l > 0.0)?;
        let per_second = view["stitchesPerSecond"].as_f64()?;
        Some(per_second / 1000.0 / length)
    }

    /// Moves the family page's play head to `fraction` of its axis.
    pub(in crate::session) fn set_family_play(&mut self, family: &FamilyPage, fraction: f64) {
        let Some(view) = self.family_view(family) else {
            return;
        };
        let length = view["play"]["length"].as_f64().unwrap_or(0.0);
        match family {
            FamilyPage::Embroidery(_) => {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                // invariant: a stitch count is far below usize::MAX and the product is positive
                let position = (fraction * length).round().max(0.0) as usize;
                self.set_embroidery_play(position);
            }
            FamilyPage::Cnc(_) => {
                self.set_cnc_play(fraction * length);
            }
            FamilyPage::Plotter(_) => self.set_plotter_play(fraction * length),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_count_of_a_check_is_its_button() {
        assert_eq!(
            split_count("Cut 1: 2 items lie outside the work area."),
            (
                "Cut 1: ".to_owned(),
                "2 items".to_owned(),
                " lie outside the work area.".to_owned()
            )
        );
        assert_eq!(
            split_count("1 item lies outside the 292.1 × 292.1 mm work area."),
            (
                String::new(),
                "1 item".to_owned(),
                " lies outside the 292.1 × 292.1 mm work area.".to_owned()
            )
        );
        assert_eq!(
            split_count("Runs 2 operations, 5 items."),
            (
                "Runs 2 operations, ".to_owned(),
                "5 items".to_owned(),
                ".".to_owned()
            )
        );
        assert_eq!(
            split_count("Nothing runs."),
            ("Nothing runs.".to_owned(), String::new(), String::new())
        );
    }
}
