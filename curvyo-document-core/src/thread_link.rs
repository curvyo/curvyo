//! A thread link on a paint (`specs/0022-color-management` R9, criteria 77 to 80, ADR 92ty).
//!
//! `stroke_thread` and `fill_thread` are atomic map registers of an object's style map: the maker,
//! code and name of the palette entry a colour was applied from, the entry's palette id and the
//! RGB it was applied with. A link is in effect only while its paint is Solid and has exactly that
//! RGB; any other colour makes it absent for every reader, so a stale link never revives. A write
//! of the paint's colour removes the register in the same commit.

use crate::plain_map::plain_map;
use std::collections::HashMap;

use loro::{LoroMap, LoroValue};

use crate::NodeId;
use crate::document::{Document, OBJECTS_TREE};
use crate::path_model::Color;
use crate::pattern_model::FillPaint;
use crate::primitive_model::ObjectSnapshot;
use crate::style_model::Style;

/// The register of the stroke's link.
pub(crate) const KEY_STROKE_THREAD: &str = "stroke_thread";
/// The register of the fill's link.
pub(crate) const KEY_FILL_THREAD: &str = "fill_thread";

const MAX_MAKER: usize = 40;
const MAX_CODE: usize = 24;
const MAX_NAME: usize = 40;
const MAX_PALETTE_BYTES: usize = 80;

/// The paint a link belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreadPaint {
    /// The stroke.
    Stroke,
    /// The fill.
    Fill,
}

impl ThreadPaint {
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::Stroke => KEY_STROKE_THREAD,
            Self::Fill => KEY_FILL_THREAD,
        }
    }
}

/// The thread a paint's colour was applied from.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ThreadLink {
    /// The thread maker, 1 to 40 characters.
    pub maker: String,
    /// The maker's code, 1 to 24 characters.
    pub code: String,
    /// The entry's name, 1 to 40 characters.
    pub name: Option<String>,
    /// The palette the entry came from (a UUID or `<extension id>/<palette id>`), at most 80 bytes.
    pub palette: String,
    /// The RGB the link was written with.
    pub rgb: Color,
}

fn text_ok(text: &str, max: usize) -> bool {
    let count = text.chars().count();
    (1..=max).contains(&count) && !text.chars().any(char::is_control)
}

fn hex(color: Color) -> String {
    format!("#{:02X}{:02X}{:02X}", color.r, color.g, color.b)
}

/// `#RRGGBB` (any case) as a colour.
fn parse_hex(text: &str) -> Option<Color> {
    let digits = text.strip_prefix('#')?;
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).ok();
    Some(Color {
        r: byte(0)?,
        g: byte(2)?,
        b: byte(4)?,
    })
}

impl ThreadLink {
    /// Whether the link follows the rules of ADR 92ty decision 1.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        text_ok(&self.maker, MAX_MAKER)
            && text_ok(&self.code, MAX_CODE)
            && self.name.as_deref().is_none_or(|n| text_ok(n, MAX_NAME))
            && !self.palette.is_empty()
            && self.palette.len() <= MAX_PALETTE_BYTES
            && !self.palette.chars().any(char::is_control)
    }

    pub(crate) fn to_value(&self) -> LoroValue {
        let mut map: HashMap<String, LoroValue> = HashMap::new();
        let mut put = |key: &str, text: &str| {
            map.insert(key.to_owned(), LoroValue::String(text.into()));
        };
        put("maker", &self.maker);
        put("code", &self.code);
        put("palette", &self.palette);
        put("rgb", &hex(self.rgb));
        if let Some(name) = &self.name {
            put("name", name);
        }
        plain_map(map)
    }

    /// The link a stored value holds; a value that breaks the rules reads as no link.
    pub(crate) fn from_value(value: &LoroValue) -> Option<Self> {
        let LoroValue::Map(map) = value else {
            return None;
        };
        let text = |key: &str| match map.get(key) {
            Some(LoroValue::String(text)) => Some(text.to_string()),
            _ => None,
        };
        let rgb = parse_hex(&text("rgb")?)?;
        let link = Self {
            maker: text("maker")?,
            code: text("code")?,
            name: text("name"),
            palette: text("palette")?,
            rgb,
        };
        link.is_valid().then_some(link)
    }

    /// Whether the link is in effect for `style`'s `paint`: the paint is Solid with this RGB. The
    /// opacity and the Paint switch do not matter (threads have no alpha).
    #[must_use]
    pub fn in_effect(&self, style: &Style, paint: ThreadPaint) -> bool {
        match paint {
            ThreadPaint::Stroke => style.stroke.color == self.rgb,
            ThreadPaint::Fill => {
                style.fill.paint == FillPaint::Colour && style.fill.color == self.rgb
            }
        }
    }
}

impl Document {
    /// The style map of the node `id`, `None` for a node that is gone.
    pub(crate) fn style_meta_of(&self, id: NodeId) -> Option<LoroMap> {
        let tree = self.loro().get_tree(OBJECTS_TREE);
        let tree_id = crate::paths::tree_id_of(id);
        tree.get_meta(tree_id).ok()
    }

    /// The link in effect on `paint` of each of `ids`, in order, `None` where there is none: a
    /// clone reads the node its style comes from (ADR 0016 section 3).
    #[must_use]
    pub fn thread_links(&self, ids: &[NodeId], paint: ThreadPaint) -> Vec<Option<ThreadLink>> {
        let read = self.read_objects();
        ids.iter()
            .map(|id| {
                let object = read.index.get(id).map(|at| &read.objects[*at])?;
                self.thread_link_of(object, paint)
            })
            .collect()
    }

    /// The link in effect on `paint` of `object`, a snapshot the caller already holds (no read
    /// of the whole document), `None` where there is none: a clone reads the node its style
    /// comes from (ADR 0016 section 3).
    #[must_use]
    pub fn thread_link_of(
        &self,
        object: &ObjectSnapshot,
        paint: ThreadPaint,
    ) -> Option<ThreadLink> {
        let source = match object {
            ObjectSnapshot::Clone(clone) => clone.chain.style_source,
            _ => object.id(),
        };
        let link = read_link(&self.style_meta_of(source)?, paint)?;
        link.in_effect(object.style(), paint).then_some(link)
    }
}

/// The link stored in `meta` for `paint`, in effect or not.
pub(crate) fn read_link(meta: &LoroMap, paint: ThreadPaint) -> Option<ThreadLink> {
    ThreadLink::from_value(&meta.get(paint.key())?.get_deep_value())
}

/// Removes the register of `paint` when it is there.
pub(crate) fn drop_link(meta: &LoroMap, paint: ThreadPaint) {
    if meta.get(paint.key()).is_some() {
        // invariant: deleting a key of an attached map cannot fail.
        let _ = meta.delete(paint.key());
    }
}

/// Writes `link` when it differs from the stored one; `true` when it was written.
pub(crate) fn write_link(meta: &LoroMap, paint: ThreadPaint, link: &ThreadLink) -> bool {
    if read_link(meta, paint).as_ref() == Some(link) {
        return false;
    }
    // invariant: inserting a plain map under a known key of an attached map cannot fail.
    let _ = meta.insert(paint.key(), link.to_value());
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link() -> ThreadLink {
        ThreadLink {
            maker: "Madeira".into(),
            code: "1147".into(),
            name: Some("Red".into()),
            palette: "curvyo.embroidery/madeira".into(),
            rgb: Color {
                r: 200,
                g: 10,
                b: 20,
            },
        }
    }

    #[test]
    fn a_link_round_trips_and_a_value_that_breaks_the_rules_reads_as_none() {
        let l = link();
        assert_eq!(ThreadLink::from_value(&l.to_value()), Some(l.clone()));
        let mut bad = l.clone();
        bad.code = String::new();
        assert_eq!(ThreadLink::from_value(&bad.to_value()), None);
        bad = l.clone();
        bad.palette = "p".repeat(81);
        assert_eq!(ThreadLink::from_value(&bad.to_value()), None);
        assert_eq!(ThreadLink::from_value(&LoroValue::I64(3)), None);
    }

    #[test]
    fn a_link_is_in_effect_only_for_its_rgb_on_a_solid_paint() {
        let l = link();
        let mut style = Style::default();
        style.stroke.color = l.rgb;
        style.fill.color = l.rgb;
        assert!(l.in_effect(&style, ThreadPaint::Stroke));
        assert!(l.in_effect(&style, ThreadPaint::Fill));
        style.fill.paint = FillPaint::Gradient;
        assert!(!l.in_effect(&style, ThreadPaint::Fill));
        style.stroke.color = Color { r: 0, g: 0, b: 0 };
        assert!(!l.in_effect(&style, ThreadPaint::Stroke));
    }
}
