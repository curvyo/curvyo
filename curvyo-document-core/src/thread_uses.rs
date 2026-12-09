//! The threads a document uses (`specs/0022-color-management` criterion 81, ADR 92ty decision 5):
//! per distinct (maker, code) the name and the number of objects, and for solid paints without a
//! link in effect each distinct RGB with its number of objects.

use std::collections::HashSet;

use crate::path_model::Color;
use crate::pattern_model::FillPaint;
use crate::primitive_model::ObjectSnapshot;
use crate::thread_link::{ThreadPaint, read_link};
use crate::{Document, NodeId};

/// One thread and how many objects use it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadUse {
    /// The thread maker.
    pub maker: String,
    /// The maker's code.
    pub code: String,
    /// The first name met for it.
    pub name: Option<String>,
    /// How many objects have it on a paint in effect.
    pub objects: usize,
}

/// One colour without a thread and how many objects paint it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColourUse {
    /// The colour.
    pub rgb: Color,
    /// How many objects paint it, solid and on.
    pub objects: usize,
}

/// What [`Document::thread_uses`] returns, in the order the objects are first met.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ThreadUses {
    /// The threads with a link in effect.
    pub threads: Vec<ThreadUse>,
    /// The solid colours that are on and have no link in effect.
    pub colours: Vec<ColourUse>,
}

impl Document {
    /// The threads the objects `only` (the whole document for `None`) use, reading each object's
    /// resolved style: a clone reads its original's link. Paints that are off are not counted.
    #[must_use]
    pub fn thread_uses(&self, only: Option<&[NodeId]>) -> ThreadUses {
        let read = self.read_objects();
        let wanted: Option<HashSet<NodeId>> = only.map(|ids| ids.iter().copied().collect());
        let mut uses = ThreadUses::default();
        for object in read.objects.iter() {
            if wanted
                .as_ref()
                .is_some_and(|set| !set.contains(&object.id()))
            {
                continue;
            }
            let style = object.style();
            let source = match object {
                ObjectSnapshot::Clone(clone) => clone.chain.style_source,
                _ => object.id(),
            };
            let mut threads: Vec<(String, String)> = Vec::new();
            let mut colours: Vec<Color> = Vec::new();
            for paint in [ThreadPaint::Stroke, ThreadPaint::Fill] {
                let (on, solid, rgb) = match paint {
                    ThreadPaint::Stroke => (style.stroke.enabled, true, style.stroke.color),
                    ThreadPaint::Fill => (
                        style.fill.enabled,
                        style.fill.paint == FillPaint::Colour,
                        style.fill.color,
                    ),
                };
                if !(on && solid) {
                    continue;
                }
                let link = self
                    .style_meta_of(source)
                    .and_then(|meta| read_link(&meta, paint))
                    .filter(|link| link.in_effect(style, paint));
                if let Some(link) = link {
                    let key = (link.maker.clone(), link.code.clone());
                    if !threads.contains(&key) {
                        threads.push(key);
                        match uses
                            .threads
                            .iter_mut()
                            .find(|t| t.maker == link.maker && t.code == link.code)
                        {
                            Some(found) => {
                                found.objects += 1;
                                if found.name.is_none() {
                                    found.name = link.name;
                                }
                            }
                            None => uses.threads.push(ThreadUse {
                                maker: link.maker,
                                code: link.code,
                                name: link.name,
                                objects: 1,
                            }),
                        }
                    }
                } else if !colours.contains(&rgb) {
                    colours.push(rgb);
                    match uses.colours.iter_mut().find(|c| c.rgb == rgb) {
                        Some(found) => found.objects += 1,
                        None => uses.colours.push(ColourUse { rgb, objects: 1 }),
                    }
                }
            }
        }
        uses
    }
}
