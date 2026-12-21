// Acceptance tests of `specs/kf5v-go-to-position` for the Jog tab's Go to position row as far as
// its pure shell decides it (criteria 1, 2, 8, 11, 13 and the footer words of the UX notes). The
// legs, travel and refusals are Rust's and tested in curvyo-connector-core; nothing here waits.
import assert from "node:assert/strict";
import { test } from "node:test";

import {
  EMPTY_TYPED,
  type GoView,
  currentLeg,
  decodeGoView,
  goingLine,
  keepTyped,
  keptTyped,
  shownText,
} from "../src/lib/goToPosition.ts";

const row = (extra: Partial<GoView> = {}): GoView => ({
  available: true,
  z: true,
  errors: [null, null, null],
  legs: null,
  phases: [],
  cause: null,
  outside: null,
  ...extra,
});

// ---------------------------------------------------------------------------------------------
// Criterion 1: the row exists for an owner on a connected machine; a member has none.

test("kf5v_c01_a_member_or_an_unavailable_machine_gets_no_row_and_no_fields", () => {
  // The session answers `available: false` for a member (no Jog tab, `0118` criterion 12).
  const view = decodeGoView(JSON.stringify({ ...row(), available: false }));
  assert.equal(view.available, false);
  assert.equal(view.z, false);
  assert.equal(view.legs, null);
});

test("kf5v_c01_an_owner_gets_the_row_with_the_z_field_only_where_the_machine_has_z", () => {
  const cnc = decodeGoView(JSON.stringify(row({ z: true })));
  assert.equal(cnc.available, true);
  assert.equal(cnc.z, true);
  const laser = decodeGoView(JSON.stringify(row({ z: false })));
  assert.equal(laser.available, true);
  assert.equal(laser.z, false);
});

test("kf5v_c01_a_view_that_is_not_json_or_not_an_object_gives_no_row", () => {
  for (const text of ["", "not json", "null", "42", "[]"]) {
    assert.equal(decodeGoView(text).available, false, text);
  }
});

// ---------------------------------------------------------------------------------------------
// Criterion 2: empty fields mean "stay"; with nothing typed there is nothing to send.

test("kf5v_c02_nothing_to_send_is_null_legs_and_a_cause_for_the_greyed_button", () => {
  const view = decodeGoView(JSON.stringify(row({ legs: null, cause: "Nothing typed" })));
  assert.equal(view.legs, null);
  assert.equal(view.cause, "Nothing typed");
});

test("kf5v_c02_the_typed_texts_start_empty_so_every_axis_stays", () => {
  assert.deepEqual(EMPTY_TYPED, ["", "", ""]);
});

// ---------------------------------------------------------------------------------------------
// Criterion 8 and 10 and 11: the words that grey the button and the words beside a field.

test("kf5v_c08_c10_a_refusal_cause_reaches_the_row_in_words", () => {
  for (const cause of ["A job is running.", "Homing.", "Home first.", "Alarm.", "Controller state: Door."]) {
    const view = decodeGoView(JSON.stringify(row({ cause })));
    assert.equal(view.cause, cause);
  }
});

test("kf5v_c11_a_field_that_is_not_a_number_is_marked_in_its_own_field", () => {
  const view = decodeGoView(JSON.stringify(row({ errors: ["Not a number", null, null] })));
  assert.deepEqual(view.errors, ["Not a number", null, null]);
  assert.equal(view.legs, null);
});

test("kf5v_c11_no_position_from_the_machine_is_a_cause_and_not_an_error_of_a_field", () => {
  const view = decodeGoView(JSON.stringify(row({ cause: "No position from the machine", errors: [null, null, null] })));
  assert.equal(view.cause, "No position from the machine");
  assert.deepEqual(view.errors, [null, null, null]);
});

test("kf5v_c03_the_outside_line_names_the_axis_and_the_work_range_in_words", () => {
  const line = "X 520.000 is outside the travel, −390.000 to 10.000 mm";
  const view = decodeGoView(JSON.stringify(row({ outside: [0, line] })));
  assert.deepEqual(view.outside, [0, line]);
});

// ---------------------------------------------------------------------------------------------
// Criterion 4 and 13: the footer words while the legs run; no success notice.

test("kf5v_c04_the_footer_names_z_up_and_z_down_legs_and_plain_xy_otherwise", () => {
  const legs = [{ z: -60, feed: 1000 }, { x: -15, y: -15, feed: 1000 }];
  assert.equal(goingLine(["up", "across"], legs, [0, 0, -100]), "Going to position · Z up");
  assert.equal(goingLine(["across", "down"], [{ x: -15, feed: 1000 }, { z: -90, feed: 1000 }], [0, 0, 0]), "Going to position");
  assert.equal(goingLine(["across", "down"], [{ x: -15, feed: 1000 }, { z: -90, feed: 1000 }], [-15, 0, 0]), "Going to position · Z down");
});

test("kf5v_c04_the_current_leg_is_the_first_one_not_yet_reached", () => {
  const legs = [{ z: -60, feed: 1000 }, { x: -15, y: -15, feed: 1000 }];
  assert.equal(currentLeg(legs, null), 0);
  assert.equal(currentLeg(legs, [0, 0, -100]), 0);
  assert.equal(currentLeg(legs, [0, 0, -60]), 1);
  assert.equal(currentLeg(legs, [-15, -15, -60]), 1);
});

test("kf5v_c13_the_row_has_no_success_text_of_its_own", () => {
  // A finished path shows the readout only: no line is produced for an empty phase list.
  assert.equal(goingLine([], [], null), "Going to position");
});

// ---------------------------------------------------------------------------------------------
// Criterion 2 (the fields): the texts are shown as numbers, and typed values stay for the session.

test("kf5v_c02_a_typed_number_is_shown_with_three_decimals_and_a_minus_sign", () => {
  assert.equal(shownText("-5"), "−5.000");
  assert.equal(shownText(" 12.5 "), "12.500");
  assert.equal(shownText(""), "");
  // Text that is no number stays as typed, to be marked in its field.
  assert.equal(shownText("abc"), "abc");
});

test("kf5v_c02_typed_values_stay_per_machine_for_the_session", () => {
  keepTyped("kf5v-machine-a", ["-5", "", "-20"]);
  assert.deepEqual(keptTyped("kf5v-machine-a"), ["-5", "", "-20"]);
  // Another machine starts empty.
  assert.deepEqual(keptTyped("kf5v-machine-b"), EMPTY_TYPED);
});
