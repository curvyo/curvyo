//! The machine's logical outputs (config format 2, ADR 57jb decision 1): what each output number
//! drives, and every rule on the list with the dotted path it is refused at.

use serde::{Deserialize, Serialize};

use super::laser::{AirChoice, AirFlow, HookId};

/// The most entries a config holds.
pub const MAX_OUTPUTS: usize = 16;

/// A logical output number, 1 to 999.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u32", into = "u32")]
pub struct OutputNo(u16);

impl OutputNo {
    /// The highest output number.
    pub const MAX: u16 = 999;

    /// The number `n`, `None` outside 1 to 999.
    #[must_use]
    pub fn new(n: u32) -> Option<Self> {
        u16::try_from(n)
            .ok()
            .filter(|n| (1..=Self::MAX).contains(n))
            .map(Self)
    }

    /// The number.
    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }
}

impl TryFrom<u32> for OutputNo {
    type Error = String;

    fn try_from(n: u32) -> Result<Self, String> {
        Self::new(n).ok_or_else(|| format!("{n} is outside 1 to {}", Self::MAX))
    }
}

impl From<OutputNo> for u32 {
    fn from(n: OutputNo) -> Self {
        u32::from(n.0)
    }
}

/// An output's name as the app shows it, 1 to 24 printable ASCII characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputName(String);

impl OutputName {
    /// The longest name.
    pub const MAX_LEN: usize = 24;

    /// `text` as a name, `None` unless 1 to 24 of space to `~`.
    #[must_use]
    pub fn new(text: &str) -> Option<Self> {
        let valid = (1..=Self::MAX_LEN).contains(&text.len())
            && text.bytes().all(|b| (0x20..=0x7e).contains(&b));
        valid.then(|| Self(text.to_owned()))
    }

    /// The name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Whether an output takes on and off (`M62` to `M65`) or a level (`M67`, `M68`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputKind {
    /// On or off.
    Digital,
    /// A level, 0 to 100 percent.
    Analog,
}

/// A controller's own output pin number, 0 to 15 (the `P` or `E` of its words).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PinNo(u8);

impl PinNo {
    /// The highest pin number.
    pub const MAX: u8 = 15;

    /// The pin `n`, `None` above 15.
    #[must_use]
    pub fn new(n: u32) -> Option<Self> {
        u8::try_from(n).ok().filter(|n| *n <= Self::MAX).map(Self)
    }

    /// The number.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

/// What an output drives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputTarget {
    /// A pin of the controller (grblHAL's `M64 P<n>`, `M67 E<n>`).
    Pin {
        /// The controller's own number.
        number: PinNo,
    },
    /// A connector add-on; `safe` is the level it is left at when a job ends.
    Hook {
        /// The add-on.
        id: HookId,
        /// The safe level, 0 to 100 (written only above 0).
        safe: AirFlow,
    },
}

/// One logical output of the machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputEntry {
    /// The logical number a job's words use.
    pub output: OutputNo,
    /// The name the app shows.
    pub name: Option<OutputName>,
    /// On/off or a level.
    pub kind: OutputKind,
    /// What it drives.
    pub target: OutputTarget,
}

/// The stored form of an entry: plain numbers and text, so every refusal names its path.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StoredEntry {
    output: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    kind: OutputKind,
    target: StoredTarget,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum StoredTarget {
    Pin {
        number: u32,
        // Read so that a pin with a safe value is refused with its path, never written.
        #[serde(default, skip_serializing)]
        safe: Option<u32>,
    },
    Hook {
        id: String,
        #[serde(default, skip_serializing_if = "is_zero")]
        safe: u32,
    },
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's `skip_serializing_if` passes a reference
const fn is_zero(n: &u32) -> bool {
    *n == 0
}

impl From<&OutputEntry> for StoredEntry {
    fn from(entry: &OutputEntry) -> Self {
        Self {
            output: u32::from(entry.output.get()),
            name: entry.name.as_ref().map(|n| n.as_str().to_owned()),
            kind: entry.kind,
            target: match &entry.target {
                OutputTarget::Pin { number } => StoredTarget::Pin {
                    number: u32::from(number.get()),
                    safe: None,
                },
                OutputTarget::Hook { id, safe } => StoredTarget::Hook {
                    id: id.as_str().to_owned(),
                    safe: u32::from(safe.get()),
                },
            },
        }
    }
}

pub(super) fn to_stored(entries: &[OutputEntry]) -> Vec<StoredEntry> {
    entries.iter().map(StoredEntry::from).collect()
}

fn entry_of(i: usize, raw: &StoredEntry) -> Result<OutputEntry, String> {
    let output = OutputNo::new(raw.output).ok_or_else(|| {
        format!(
            "outputs[{i}].output: {} is outside 1 to {}",
            raw.output,
            OutputNo::MAX
        )
    })?;
    let name = raw
        .name
        .as_deref()
        .map(|text| {
            OutputName::new(text).ok_or_else(|| {
                format!(
                    "outputs[{i}].name: is not 1 to {} printable ASCII characters",
                    OutputName::MAX_LEN
                )
            })
        })
        .transpose()?;
    let target = match &raw.target {
        StoredTarget::Pin { number, safe } => {
            if safe.is_some() {
                return Err(format!(
                    "outputs[{i}].target.pin.safe: a pin has no safe value"
                ));
            }
            let number = PinNo::new(*number).ok_or_else(|| {
                format!(
                    "outputs[{i}].target.pin.number: {number} is outside 0 to {}",
                    PinNo::MAX
                )
            })?;
            OutputTarget::Pin { number }
        }
        StoredTarget::Hook { id, safe } => {
            let id = HookId::new(id).ok_or_else(|| {
                format!("outputs[{i}].target.hook.id: {id} is not 1 to 32 of a-z, 0-9 and -")
            })?;
            let safe = u8::try_from(*safe)
                .ok()
                .and_then(AirFlow::new)
                .ok_or_else(|| {
                    format!("outputs[{i}].target.hook.safe: {safe} is outside 0 to 100")
                })?;
            OutputTarget::Hook { id, safe }
        }
    };
    Ok(OutputEntry {
        output,
        name,
        kind: raw.kind,
        target,
    })
}

/// The entries of a stored list, each refused at its own path, then the rules between them.
pub(super) fn read_list(raw: &[StoredEntry], air: &AirChoice) -> Result<Vec<OutputEntry>, String> {
    if raw.len() > MAX_OUTPUTS {
        return Err(format!(
            "outputs[{MAX_OUTPUTS}]: at most {MAX_OUTPUTS} outputs"
        ));
    }
    let entries = raw
        .iter()
        .enumerate()
        .map(|(i, r)| entry_of(i, r))
        .collect::<Result<Vec<_>, _>>()?;
    check_list(&entries, air)?;
    Ok(entries)
}

/// The rules between entries and the air choice: no number twice, one device on one entry, an air
/// output that an analog entry holds, and no entry on the device of a format-1 air choice.
fn check_list(entries: &[OutputEntry], air: &AirChoice) -> Result<(), String> {
    for (i, entry) in entries.iter().enumerate() {
        let earlier = &entries[..i];
        if let Some(j) = earlier.iter().position(|e| e.output == entry.output) {
            return Err(format!(
                "outputs[{i}].output: {} is also outputs[{j}]",
                entry.output.get()
            ));
        }
        match &entry.target {
            OutputTarget::Hook { id, .. } => {
                let same = |e: &OutputEntry| matches!(&e.target, OutputTarget::Hook { id: o, .. } if o == id);
                if let Some(j) = earlier.iter().position(same) {
                    return Err(format!(
                        "outputs[{i}].target.hook: {} is already driven by outputs[{j}]",
                        id.as_str()
                    ));
                }
                if matches!(air, AirChoice::Marker { hook, .. } if hook == id) {
                    return Err(format!(
                        "outputs[{i}].target.hook: {} is the laser's air pump",
                        id.as_str()
                    ));
                }
            }
            OutputTarget::Pin { number } => {
                let same = |e: &OutputEntry| {
                    e.kind == entry.kind
                        && matches!(&e.target, OutputTarget::Pin { number: o } if o == number)
                };
                if let Some(j) = earlier.iter().position(same) {
                    return Err(format!(
                        "outputs[{i}].target.pin: {} is already driven by outputs[{j}]",
                        number.get()
                    ));
                }
                if entry.kind == OutputKind::Analog
                    && matches!(air, AirChoice::Analog { output, .. } if output.get() == number.get())
                {
                    return Err(format!(
                        "outputs[{i}].target.pin: {} is the laser's air pump",
                        number.get()
                    ));
                }
            }
        }
    }
    if let AirChoice::Output { output, .. } = air {
        match entries.iter().find(|e| e.output == *output) {
            None => {
                return Err(format!("laser.air.output: {} is no output", output.get()));
            }
            Some(e) if e.kind == OutputKind::Digital => {
                return Err(format!("laser.air.output: {} is digital", output.get()));
            }
            Some(_) => {}
        }
    }
    Ok(())
}
