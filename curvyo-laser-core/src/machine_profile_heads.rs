//! The exchangeable heads of a laser machine profile, their edits and their stored shapes
//! (`specs/qg91-machine-heads` adrs H1 to H4, H12; criteria 1 to 3, 7, 10, 11, 26, 30, 31).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::head_spot::SpotSize;
use crate::machine_profile::{FeedRate, ProfileValues, is_valid_name};

/// The most heads one machine holds (the work areas' bound).
pub const MAX_HEADS: usize = 16;

/// The highest Max feed a head takes, mm/min (`specs/qg91-machine-heads` criterion 2); the
/// effective limit is capped at the machine's Max feed anyway.
const MAX_HEAD_FEED: u64 = 24_000;

/// A head's optical power in whole tenths of a watt, 0.1 to 1,000 W: stored as entered, never
/// guessed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OpticalPower(u32);

impl OpticalPower {
    /// The smallest power, 0.1 W, in tenths.
    pub const MIN_TENTHS: u32 = 1;
    /// The largest power, 1,000 W, in tenths.
    pub const MAX_TENTHS: u32 = 10_000;

    /// The power of `tenths` tenths of a watt, `None` outside 0.1 to 1,000 W.
    #[must_use]
    pub fn from_tenths(tenths: u32) -> Option<Self> {
        (Self::MIN_TENTHS..=Self::MAX_TENTHS)
            .contains(&tenths)
            .then_some(Self(tenths))
    }

    /// The typed power in watts rounded to a tenth, `None` for a number that is not finite or
    /// lies outside the range once rounded.
    #[must_use]
    pub fn from_watts(watts: f64) -> Option<Self> {
        let tenths = (watts * 10.0).round();
        if !tenths.is_finite() || tenths < f64::from(Self::MIN_TENTHS) {
            return None;
        }
        if tenths > f64::from(Self::MAX_TENTHS) {
            return None;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // 1 to 10,000
        Self::from_tenths(tenths as u32)
    }

    /// A stored power: a number that already is a whole number of tenths.
    pub(crate) fn from_stored(watts: f64) -> Option<Self> {
        let scaled = watts * 10.0;
        ((scaled - scaled.round()).abs() < 1e-6)
            .then(|| Self::from_watts(watts))
            .flatten()
    }

    /// The power in tenths of a watt.
    #[must_use]
    pub const fn tenths(self) -> u32 {
        self.0
    }

    /// The power in watts.
    #[must_use]
    pub fn watts(self) -> f64 {
        f64::from(self.0) / 10.0
    }
}

/// One exchangeable laser module of a machine with its own limits. A mode switched on the
/// module (40 W or 20 W) is its own head (Frage xrkb B).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Head {
    /// A lowercase UUID v4 from caller bytes; the page's pick names it.
    pub id: String,
    /// 1 to 60 characters, not unique.
    pub name: String,
    /// The optical power; `None` is unknown, never guessed.
    pub optical_power: Option<OpticalPower>,
    /// The head's own feed limit; `None` is the machine's.
    pub max_feed: Option<FeedRate>,
    /// The spot size; `None` is unknown, never guessed (criterion 26).
    pub spot: Option<SpotSize>,
}

/// Why a head edit was refused; the text is the field's chip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum HeadError {
    /// The name is blank or longer than 60 characters.
    #[error("Enter a name of 1 to 60 characters.")]
    Name,
    /// The power lies outside 0.1 to 1,000 W.
    #[error("Power is 0.1 to 1,000 W.")]
    Power,
    /// The feed lies outside 1 to 24,000 mm/min.
    #[error("Max feed is 1 to 24,000 mm/min.")]
    Feed,
    /// The spot size lies outside 0.01 to 2 mm (criterion 26).
    #[error("Spot size is 0.01 to 2 mm.")]
    Spot,
    /// The machine holds [`MAX_HEADS`] heads already.
    #[error("A machine has at most 16 heads.")]
    TooMany,
}

impl Head {
    /// The Name field: trimmed, 1 to 60 characters.
    ///
    /// # Errors
    /// [`HeadError::Name`]; the head is unchanged.
    pub fn set_name(&mut self, typed: &str) -> Result<(), HeadError> {
        let name = typed.trim();
        if !is_valid_name(name) {
            return Err(HeadError::Name);
        }
        name.clone_into(&mut self.name);
        Ok(())
    }

    /// The Power field: `None` (an empty field) stores "unknown".
    ///
    /// # Errors
    /// [`HeadError::Power`]; the head is unchanged.
    pub fn set_power(&mut self, typed: Option<f64>) -> Result<(), HeadError> {
        self.optical_power = typed
            .map(|watts| OpticalPower::from_watts(watts).ok_or(HeadError::Power))
            .transpose()?;
        Ok(())
    }

    /// The Max feed field, a whole number of mm/min: `None` (an empty field) takes the machine's.
    ///
    /// # Errors
    /// [`HeadError::Feed`]; the head is unchanged.
    pub fn set_feed(&mut self, typed: Option<f64>) -> Result<(), HeadError> {
        self.max_feed = typed
            .map(|feed| {
                let rounded = feed.round();
                #[allow(clippy::cast_precision_loss)] // invariant: 24,000 is exact in f64
                if !(f64::from(FeedRate::MIN)..=MAX_HEAD_FEED as f64).contains(&rounded) {
                    return Err(HeadError::Feed);
                }
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // in range
                FeedRate::new(rounded as u64).ok_or(HeadError::Feed)
            })
            .transpose()?;
        Ok(())
    }
}

/// Appends a head `id` named "Head n" (the first free number) with no power and no feed
/// (criterion 2).
///
/// # Errors
/// [`HeadError::TooMany`] at [`MAX_HEADS`] heads.
pub fn add_head(heads: &mut Vec<Head>, id: String) -> Result<(), HeadError> {
    if heads.len() >= MAX_HEADS {
        return Err(HeadError::TooMany);
    }
    let number = (1..=MAX_HEADS + 1)
        .find(|n| {
            let name = format!("Head {n}");
            !heads.iter().any(|head| head.name == name)
        })
        .unwrap_or(1);
    heads.push(Head {
        id,
        name: format!("Head {number}"),
        optical_power: None,
        max_feed: None,
        spot: None,
    });
    Ok(())
}

impl ProfileValues {
    /// The head `active` names, else the first head (criterion 3); `None` without heads.
    #[must_use]
    pub fn active_head(&self, active: Option<&str>) -> Option<&Head> {
        active
            .and_then(|id| self.heads.iter().find(|head| head.id == id))
            .or_else(|| self.heads.first())
    }

    /// The values a job runs with when head `active` is on the machine (adrs H3): the head's feed
    /// limit instead of the machine's, but never above it; an empty head feed or no head is the
    /// machine's own values.
    #[must_use]
    pub fn effective(&self, active: Option<&str>) -> Self {
        let mut values = self.clone();
        let limit = self.active_head(active).and_then(|head| head.max_feed);
        if let Some(limit) = limit.filter(|limit| limit.get() < self.max_feed.get()) {
            values.max_feed = limit;
        }
        values
    }
}

/// A head as a record and a page copy store it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct HeadJson {
    id: String,
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    optical_power_w: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    max_feed_mm_per_min: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    spot_mm: Option<f64>,
}

impl HeadJson {
    /// Whether the head stores a spot size (record format 11 and later).
    pub(crate) const fn has_spot(&self) -> bool {
        self.spot_mm.is_some()
    }
}

/// The stored shape of `heads`.
pub(crate) fn write_heads(heads: &[Head]) -> Vec<HeadJson> {
    heads
        .iter()
        .map(|head| HeadJson {
            id: head.id.clone(),
            name: head.name.clone(),
            optical_power_w: head.optical_power.map(OpticalPower::watts),
            max_feed_mm_per_min: head.max_feed.map(|feed| u64::from(feed.get())),
            spot_mm: head.spot.map(SpotSize::mm),
        })
        .collect()
}

/// The heads of a record: every one valid, ids distinct, at most [`MAX_HEADS`]; `None` for any
/// damage (the record is damaged).
pub(crate) fn read_heads(stored: Vec<HeadJson>) -> Option<Vec<Head>> {
    if stored.len() > MAX_HEADS {
        return None;
    }
    let mut heads: Vec<Head> = Vec::with_capacity(stored.len());
    for json in stored {
        let head = strict_head(json)?;
        if heads.iter().any(|other| other.id == head.id) {
            return None;
        }
        heads.push(head);
    }
    Some(heads)
}

fn strict_head(json: HeadJson) -> Option<Head> {
    if !crate::record_envelope::is_record_id(&json.id) || !is_valid_name(&json.name) {
        return None;
    }
    let optical_power = match json.optical_power_w {
        None => None,
        Some(watts) => Some(OpticalPower::from_stored(watts)?),
    };
    let max_feed = match json.max_feed_mm_per_min {
        None => None,
        Some(feed) => Some(FeedRate::new(feed)?),
    };
    let spot = match json.spot_mm {
        None => None,
        Some(mm) => Some(SpotSize::from_stored(mm)?),
    };
    Some(Head {
        id: json.id,
        name: json.name,
        optical_power,
        max_feed,
        spot,
    })
}

/// The heads of a page copy and how many values were damaged: a list that is no list reads
/// empty, a head with no readable id or name is skipped, a power or feed that does not read is
/// empty, each counted once (criteria 9, 10; nothing is repaired on read).
pub(crate) fn read_heads_lenient(stored: &Value) -> (Vec<Head>, usize) {
    let Some(list) = stored.as_array() else {
        return (Vec::new(), 1);
    };
    let mut damaged = 0;
    let mut heads: Vec<Head> = Vec::new();
    for entry in list.iter().take(MAX_HEADS) {
        let id = entry.get("id").and_then(Value::as_str);
        let name = entry.get("name").and_then(Value::as_str);
        let (Some(id), Some(name)) = (id, name) else {
            damaged += 1;
            continue;
        };
        if !crate::record_envelope::is_record_id(id)
            || !is_valid_name(name)
            || heads.iter().any(|head| head.id == id)
        {
            damaged += 1;
            continue;
        }
        let power = entry.get("optical_power_w");
        let optical_power = power
            .and_then(Value::as_f64)
            .and_then(OpticalPower::from_stored);
        let feed = entry.get("max_feed_mm_per_min");
        let max_feed = feed.and_then(Value::as_u64).and_then(FeedRate::new);
        let stored_spot = entry.get("spot_mm");
        let spot = stored_spot
            .and_then(Value::as_f64)
            .and_then(SpotSize::from_stored);
        damaged += usize::from(power.is_some() && optical_power.is_none())
            + usize::from(feed.is_some() && max_feed.is_none())
            + usize::from(stored_spot.is_some() && spot.is_none());
        heads.push(Head {
            id: id.to_owned(),
            name: name.to_owned(),
            optical_power,
            max_feed,
            spot,
        });
    }
    damaged += usize::from(list.len() > MAX_HEADS);
    (heads, damaged)
}

/// The JSON list a page copy stores for `heads`.
pub(crate) fn heads_value(heads: &[Head]) -> Value {
    // invariant: `HeadJson` holds only strings and numbers, which always serialise
    serde_json::to_value(write_heads(heads)).unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record_envelope::new_record_id;

    fn head(n: u8, feed: Option<u64>) -> Head {
        Head {
            id: new_record_id([n; 16]),
            name: format!("Head {n}"),
            optical_power: None,
            max_feed: feed.and_then(FeedRate::new),
            spot: None,
        }
    }

    #[test]
    fn a_name_is_one_to_sixty_characters_trimmed() {
        let mut h = head(1, None);
        assert_eq!(h.set_name("  LU3-40A 40 W "), Ok(()));
        assert_eq!(h.name, "LU3-40A 40 W");
        assert_eq!(h.set_name(&"x".repeat(60)), Ok(()));
        assert_eq!(h.set_name(&"x".repeat(61)), Err(HeadError::Name));
        assert_eq!(h.set_name("   "), Err(HeadError::Name));
        assert_eq!(h.name.len(), 60, "a refusal changes nothing");
    }

    #[test]
    fn power_is_a_tenth_of_a_watt_up_to_a_thousand_and_empty_is_unknown() {
        let mut h = head(1, None);
        for (typed, tenths) in [(0.1, 1), (40.0, 400), (10.04, 100), (1000.0, 10_000)] {
            assert_eq!(h.set_power(Some(typed)), Ok(()), "{typed}");
            assert_eq!(h.optical_power.map(OpticalPower::tenths), Some(tenths));
        }
        assert!((h.optical_power.unwrap().watts() - 1000.0).abs() < 1e-9);
        for bad in [0.0, 0.04, 1000.1, -5.0, f64::NAN, f64::INFINITY] {
            assert_eq!(h.set_power(Some(bad)), Err(HeadError::Power), "{bad}");
        }
        assert_eq!(h.optical_power.map(OpticalPower::tenths), Some(10_000));
        assert_eq!(h.set_power(None), Ok(()));
        assert_eq!(h.optical_power, None);
    }

    #[test]
    fn a_feed_is_a_whole_rate_in_the_feed_range_and_empty_is_the_machines() {
        let mut h = head(1, None);
        assert_eq!(h.set_feed(Some(18_000.0)), Ok(()));
        assert_eq!(h.max_feed, FeedRate::new(18_000));
        assert_eq!(h.set_feed(Some(1.0)), Ok(()));
        assert_eq!(h.set_feed(Some(24_000.0)), Ok(()));
        for bad in [0.0, 24_001.0, 30_000.0, -1.0, f64::NAN] {
            assert_eq!(h.set_feed(Some(bad)), Err(HeadError::Feed), "{bad}");
        }
        assert_eq!(h.max_feed, FeedRate::new(24_000));
        assert_eq!(h.set_feed(None), Ok(()));
        assert_eq!(h.max_feed, None);
        let text = HeadError::Feed.to_string();
        assert!(text.contains(&crate::grouped(MAX_HEAD_FEED)));
    }

    #[test]
    fn add_names_the_first_free_number_and_stops_at_sixteen() {
        let mut heads = Vec::new();
        for n in 0..3 {
            add_head(&mut heads, new_record_id([n; 16])).unwrap();
        }
        let names: Vec<&str> = heads.iter().map(|h| h.name.as_str()).collect();
        assert_eq!(names, ["Head 1", "Head 2", "Head 3"]);
        assert!(
            heads
                .iter()
                .all(|h| h.optical_power.is_none() && h.max_feed.is_none())
        );
        heads.remove(1);
        add_head(&mut heads, new_record_id([9; 16])).unwrap();
        assert_eq!(heads[2].name, "Head 2", "the first free number");
        while heads.len() < MAX_HEADS {
            let id = new_record_id([u8::try_from(heads.len()).unwrap() + 20; 16]);
            add_head(&mut heads, id).unwrap();
        }
        assert_eq!(
            add_head(&mut heads, new_record_id([99; 16])),
            Err(HeadError::TooMany)
        );
    }

    fn machine_with(feed: u32, heads: Vec<Head>) -> ProfileValues {
        ProfileValues {
            max_feed: FeedRate::new(u64::from(feed)).unwrap(),
            heads,
            ..ProfileValues::default()
        }
    }

    /// Criterion 4: the head's limit, never above the machine's; an empty feed is the machine's.
    #[test]
    fn the_effective_limit_is_the_lower_of_the_head_and_the_machine() {
        let big = head(1, Some(18_000));
        let small = head(2, None);
        let values = machine_with(24_000, vec![big.clone(), small.clone()]);
        assert_eq!(values.effective(Some(&big.id)).max_feed.get(), 18_000);
        assert_eq!(values.effective(Some(&small.id)).max_feed.get(), 24_000);
        assert_eq!(
            values.effective(None).max_feed.get(),
            18_000,
            "first is default"
        );
        assert_eq!(values.effective(Some("gone")).max_feed.get(), 18_000);
        let slow = machine_with(12_000, vec![big.clone()]);
        assert_eq!(slow.effective(Some(&big.id)).max_feed.get(), 12_000);
        let plain = machine_with(24_000, Vec::new());
        assert_eq!(
            plain.effective(Some("x")),
            plain,
            "no heads is the identity"
        );
        assert_eq!(
            values.max_feed.get(),
            24_000,
            "the machine's own value stays"
        );
    }

    #[test]
    fn a_record_list_refuses_damage_and_a_copy_list_reads_what_it_can() {
        let mut one = head(1, Some(18_000));
        one.optical_power = OpticalPower::from_tenths(400);
        let stored = write_heads(&[one.clone()]);
        assert_eq!(read_heads(stored.clone()), Some(vec![one.clone()]));
        let mut bad = stored.clone();
        bad[0].name = " ".to_owned();
        assert_eq!(read_heads(bad), None);
        let mut odd = stored.clone();
        odd[0].optical_power_w = Some(40.05);
        assert_eq!(read_heads(odd), None, "not a whole tenth");
        let twice = vec![stored[0].clone(), stored[0].clone()];
        assert_eq!(read_heads(twice), None);

        let value = heads_value(&[one.clone()]);
        assert_eq!(read_heads_lenient(&value), (vec![one.clone()], 0));
        let mut text = value.clone();
        text[0]["optical_power_w"] = Value::from("40 W");
        let (read, damaged) = read_heads_lenient(&text);
        assert_eq!((read[0].optical_power, damaged), (None, 1));
        assert_eq!(read[0].max_feed, one.max_feed, "the rest of the head stays");
        let (none, damaged) = read_heads_lenient(&Value::from("nope"));
        assert_eq!((none.len(), damaged), (0, 1));
    }
}
