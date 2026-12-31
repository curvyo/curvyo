//! A pin's or grid's origin offered and copied as a reference point
//! (`specs/0140-laser-positioning` criterion 14, `adrs.md` P3, `ux-notes.md` LP25, LP26).

use curvyo_document_core::{NodeId, Point, USE_FIXTURE_POINT_COMMIT_LABEL};
use curvyo_laser_core::job::{PagePoints, machine_mm_of_work, work_point_of_page};
use curvyo_laser_core::{FixtureKind, Lattice};
use curvyo_library_core::{MAX_POINTS, MachineMm, ReferencePoint};
use serde::Serialize;
use std::collections::BTreeMap;

use super::super::Session;
use super::placed::{PageFixtures, PlacedFixture};
use super::profile_sets::SetsHome;
use super::shape::Shape;

/// The "Use as reference point" button of a fixture row (LP25).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UseAsPointView {
    /// The list it adds to: `page` for a job fixture, `profile` for a machine set's fixture.
    pub list: &'static str,
    /// Whether that list holds 100 points (the button greys, LP26).
    pub full: bool,
}

/// What the status line says when the profile cannot take a point.
const NO_PROFILE: &str = "The machine profile cannot take a point.";

/// The list a fixture's origin is copied into.
enum Target {
    Page,
    /// The user profile record with this id.
    Profile(String),
}

impl Session {
    /// Which list `fixture` adopts into; `None` for any other kind than a pin or a grid, for a
    /// set read only here and off a laser page (LP25).
    fn adoption_target(&self, fixtures: &PageFixtures, fixture: &PlacedFixture) -> Option<Target> {
        self.active_manufacturing()?;
        if fixture.read_only
            || !matches!(fixture.kind, FixtureKind::Pin | FixtureKind::EngravedGrid)
        {
            return None;
        }
        if fixture.set.is_none() {
            return Some(Target::Page);
        }
        let page = self.document.manufacturing(fixtures.manufacturing)?;
        match self.sets_home(&page) {
            SetsHome::Editable(id) => Some(Target::Profile(id)),
            _ => None,
        }
    }

    /// The origin of `fixture` on the page in mm from the page's top left: a grid's origin or the
    /// first centre of a pin (LP26).
    fn adoption_origin(fixtures: &PageFixtures, fixture: &PlacedFixture) -> Option<Point> {
        match &fixture.shape {
            Shape::Grid(spec) => Some(Lattice::new(*spec, fixtures.page.size).origin()),
            Shape::Pin { .. } => {
                let first = fixture.shape.local_centres().first().copied()?;
                Some(fixture.matrix.apply_point(first))
            }
            _ => None,
        }
    }

    /// The button of each pin and grid row of the active page by the row's id (LP25); computed,
    /// never stored, and apart from the view so that a view stays the same before and after a
    /// reopen on a computer without the profile.
    #[must_use]
    pub fn fixture_point_offers(&self) -> BTreeMap<String, UseAsPointView> {
        let Some(fixtures) = self.active_fixtures() else {
            return BTreeMap::new();
        };
        let page_full = self
            .active_manufacturing()
            .is_some_and(|m| PagePoints::read(&m.process_values).full());
        fixtures
            .fixtures
            .iter()
            .filter_map(|f| {
                let offer = match self.adoption_target(&fixtures, f)? {
                    Target::Page => UseAsPointView {
                        list: "page",
                        full: page_full,
                    },
                    Target::Profile(id) => UseAsPointView {
                        list: "profile",
                        full: self
                            .own_points(&id)
                            .is_none_or(|own| own.all().len() >= MAX_POINTS),
                    },
                };
                Some((f.id.full_id(), offer))
            })
            .collect()
    }

    /// [`Session::fixture_point_offers`] as JSON (`{"<id>": {"list", "full"}}`).
    #[must_use]
    pub fn fixture_point_offers_json(&self) -> String {
        serde_json::to_string(&self.fixture_point_offers()).unwrap_or_else(|_| "{}".to_owned())
    }

    /// "Use as reference point" (criterion 14): a plain copy of the origin of the pin or grid `id`,
    /// named after it, in the page's list (one history step) or, for a machine set's fixture, in
    /// the profile's list (a library write, as the Jog tab's, no step). A profile point is the
    /// work position plus the reported work offset (taken as 0 without one, `adrs.md` P3).
    /// The sentence for the status line: what was added, or why nothing was; empty when `id` is
    /// not offered.
    pub fn use_fixture_as_reference_point(&mut self, id: NodeId, now_ms: i64) -> String {
        let Some((fixtures, fixture)) = self.page_fixture(id) else {
            return String::new();
        };
        let (Some(target), Some(origin), Some((frame, _))) = (
            self.adoption_target(&fixtures, &fixture),
            Self::adoption_origin(&fixtures, &fixture),
            self.print_and_cut_frame(),
        ) else {
            return String::new();
        };
        let work = work_point_of_page(&frame, origin.x, origin.y);
        let name = fixture.name.clone();
        let result: Result<&str, String> = match &target {
            Target::Page => self
                .edit_page_points(USE_FIXTURE_POINT_COMMIT_LABEL, |p| p.added(&name, work))
                .map(|_| "page")
                .map_err(|e| e.to_string()),
            Target::Profile(profile) => {
                let (x, y) = machine_mm_of_work(work, self.work_offset_of(profile));
                self.adopt_into_profile(profile, &name, (x, y), now_ms)
                    .map(|()| "profile")
            }
        };
        match result {
            Ok(list) => format!("{name} added to the {list} points"),
            Err(cause) => cause,
        }
    }

    fn adopt_into_profile(
        &mut self,
        profile: &str,
        name: &str,
        (x, y): (f64, f64),
        now_ms: i64,
    ) -> Result<(), String> {
        let mut list = self
            .own_points(profile)
            .ok_or_else(|| NO_PROFILE.to_owned())?;
        let point = ReferencePoint {
            name: name.to_owned(),
            x: MachineMm(x),
            y: MachineMm(y),
            z: None,
        };
        list.add(point).map_err(|e| e.to_string())?;
        if self.store_points(profile, list, now_ms) {
            Ok(())
        } else {
            Err(NO_PROFILE.to_owned())
        }
    }
}
