//! Four module groups. The one font licence list (ADR 0099). The safety checklist of each machine
//! family and the rule that shows it (`specs/bjx3-safety-notices`). The per-user machine records shared
//! by every machine family (ADR 0097 §4):
//! their envelope, `kind`, merge, `connection` value and named work areas. And the protocols of the online template
//! library (`specs/0138-template-library`, ADR 0085) as pure
//! functions: the text of the sources file, the catalogue index and its checks, the Iconify
//! request builders and parsers, the hash check of a downloaded file, and the fuzzy matcher of the
//! library browser (`specs/0152-library-browser`, ADR 0086) with its keyword file (`specs/0153`,
//! ADR 0087).
//!
//! Pure and wasm-compatible (`CLAUDE.md` §6): no filesystem, network, clock or UI. The host sends
//! the [`Request`]s this crate builds and hands the answers back as bytes.

#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod calibrate_axis;
mod catalogue;
mod catalogue_font;
mod connection;
mod correction;
mod error;
mod fold;
mod fold_table;
mod font_licence;
mod hidden_builtins;
mod iconify;
mod iconify_listing;
mod iconify_tile;
mod keywords;
mod machine_shape;
mod operation_output;
mod program_lines;
mod record_envelope;
mod record_kind;
mod record_merge;
mod reference_points;
mod request;
mod safety_notice;
mod search;
mod search_related;
mod setup_assistant;
mod setup_classes;
mod setup_test_events;
mod setup_test_levels;
mod setup_test_run;
mod setup_units;
mod sources;
mod verify;
mod work_areas;

pub use calibrate_axis::{
    CalAction, CalEvent, CalPhase, CalResult, CalibrateRun, IDLE_LIMIT, default_commanded,
};
pub use catalogue::{
    CATALOGUE_FILE, Catalogue, FontEntry, Licence, MAX_INDEX_BYTES, MAX_PICTURE_BYTES,
    MAX_TEMPLATE_BYTES, MAX_TEMPLATES, SUPPORTED_CATALOGUE_FORMAT, TemplateEntry,
    font_licence_is_known, is_catalogue_path, needs_credit,
};
pub use catalogue_font::{FontCatalogueEntry, MAX_CATALOGUE_FONT_BYTES, MAX_FONTS};
pub use connection::{BaudRate, Connection, ConnectionJson, MAX_CONNECTION_CHARS, is_machine_id};
pub use correction::{
    Accuracy, Change, Drift, Expiry, FAR_RATIO, Life, METER_ACCURACY_PERCENT, MeasureError,
    Measured, Measurement, Outcome, Proposal as Correction, Quantity, SECOND_ENTRY_MM,
    SECOND_ENTRY_PERCENT, SecondError, Source, clock, clock_is_sane, correct, drift, percent_text,
    round3, second_entry, state_is_idle, steps_formula, steps_text,
};
pub use error::{
    CatalogueError, Failure, IconifyError, KeywordsError, RequestError, SourcesError, VerifyError,
};
pub use fold::fold;
pub use font_licence::FontLicence;
pub use hidden_builtins::{
    HIDDEN_FORMAT_VERSION, HiddenError, is_builtin_id, read_hidden, write_hidden,
};
pub use iconify::{
    IconBody, IconRef, IconSet, MAX_ICONIFY_BYTES, MAX_SEARCH_RESULTS, MAX_WORDS_CHARS,
    Millimetres, SearchAnswer, collection_request, collections_request, icon_svg, icon_svg_mm,
    icons_request, parse_collection, parse_collections, parse_icons, parse_search, search_request,
    search_words,
};
pub use iconify_listing::{SetListing, parse_set_listing};
pub use iconify_tile::{Rgb8, has_fixed_colour, icon_tile_svg};
pub use keywords::{IconWords, KeywordSource, Keywords, MAX_KEYWORDS_BYTES, MAX_RELATED};
pub use machine_shape::{
    Answer, Axis, Drive, Kinematics, MachineKind, MachineShape, MillClass, Rigidity, ShapeJson,
};
pub use operation_output::{KEY as OPERATION_OUTPUT_KEY, LevelPct, OperationOutput};
pub use program_lines::{
    Cut, LINE_LENGTH, LineFlag, MAX_CHARS, MAX_LINES, ProgramLines, field_flags, fill, flags,
    limited, lines_of, text_of,
};
pub use record_envelope::{
    EnvelopeError, LibraryWrite, MAX_RECORD_BYTES, RECORD_SUFFIX, is_record_id, new_record_id,
    open, open_family, pretty, record_file_name, record_id,
};
pub use record_kind::{Family, KindRead, record_kind};
pub use record_merge::{CONFLICT_SUFFIX, MergeReason, RecordMerge, conflict_id, merge_record};
pub use reference_points::{
    MAX_NAME_CHARS as MAX_POINT_NAME_CHARS, MAX_POINTS, MachineMm,
    PointError as ReferencePointError, ReferencePoint, ReferencePoints,
};
pub use request::{
    READY_ADDRESS, READY_HOST, READY_STITCH_FONTS_ADDRESS, Request, SourceKind, base_address,
    host_of, is_ready, is_ready_stitch_fonts,
};
pub use safety_notice::{Hazard, NOTICE_ORDER, Notice, notice, shows};
pub use search::{
    MAX_QUERY_CHARS, Scratch, SearchIndex, WEIGHT_ALIAS, WEIGHT_CATEGORY, WEIGHT_KEYWORD,
    WEIGHT_NAME, WEIGHT_RELATED, WEIGHT_SOURCE, WEIGHT_TAG, Weight, Why,
};
pub use setup_assistant::{
    COREXY_NOTE, CurrentValues, HomingFeed, Kind, Mark, Proposal, Proposed, Target, propose,
};
pub use setup_classes::{CLASSES, Class, ClassRow, HOMING, Homing, JUNCTION, JUNCTION_WHY, row};
pub use setup_test_events::{
    CheckLine, Choice, Ending, Fact, Phase, Return, RunAction, RunEvent, Rung, WriteResult,
};
pub use setup_test_levels::{AxisNumbers, Level, held_above_cap, levels, levels_of};
pub use setup_test_run::{TestRun, step};
pub use setup_units::{
    AccelMmS2, DeviationMm, LengthMm, RateMmMin, StepsPerMm, TOLERANCE, Triple, Watts,
};
pub use sources::{AddRefusal, Millis, SOURCES_FILE, SourceEntry, Sources, TokenRefusal};
pub use verify::{sha256_hex, verify};
pub use work_areas::{
    MAX_AREA_NAME_CHARS, MAX_SIDE_MM, MAX_WORK_AREAS, MIN_SIDE_MM, NamedArea, WorkArea, areas_of,
    areas_valid, areas_value, next_area_name, valid_area_name,
};
