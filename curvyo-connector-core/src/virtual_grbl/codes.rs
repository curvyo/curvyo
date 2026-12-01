//! The GRBL 1.1 error and alarm numbers the virtual GRBL answers with, as the GRBL 1.1
//! documentation lists them (`doc/csv/error_codes_en_US.csv`, `alarm_codes_en_US.csv`).

/// `error:1` Expected command letter.
pub const EXPECTED_COMMAND_LETTER: u16 = 1;
/// `error:2` Bad number format.
pub const BAD_NUMBER_FORMAT: u16 = 2;
/// `error:3` Invalid statement (`$` command).
pub const INVALID_STATEMENT: u16 = 3;
/// `error:4` Value < 0.
pub const NEGATIVE_VALUE: u16 = 4;
/// `error:5` Setting disabled (`$H` with homing off).
pub const SETTING_DISABLED: u16 = 5;
/// `error:8` Not idle.
pub const NOT_IDLE: u16 = 8;
/// `error:9` G-code lock (alarm or jog state).
pub const GCODE_LOCK: u16 = 9;
/// `error:10` Homing not enabled (soft limits need homing).
pub const HOMING_NOT_ENABLED: u16 = 10;
/// `error:11` Line overflow (more than 79 characters after stripping).
pub const LINE_OVERFLOW: u16 = 11;
/// `error:15` Travel exceeded (a jog beyond the soft limits).
pub const TRAVEL_EXCEEDED: u16 = 15;
/// `error:16` Invalid jog command.
pub const INVALID_JOG: u16 = 16;
/// `error:20` Unsupported command (`M6`, `G81`, ...).
pub const UNSUPPORTED_COMMAND: u16 = 20;
/// `error:21` Modal group violation.
pub const MODAL_GROUP_VIOLATION: u16 = 21;
/// `error:22` Undefined feed rate.
pub const UNDEFINED_FEED_RATE: u16 = 22;
/// `error:25` Repeated word.
pub const REPEATED_WORD: u16 = 25;

/// `ALARM:2` Soft limit: a motion target exceeds the machine travel.
pub const ALARM_SOFT_LIMIT: u16 = 2;
/// `ALARM:3` Reset while in motion.
pub const ALARM_RESET_IN_MOTION: u16 = 3;
/// `error:24` Axis command conflict (two commands in one block that both use the axis words).
pub const AXIS_COMMAND_CONFLICT: u16 = 24;
/// `error:26` No axis words where the command needs them.
pub const NO_AXIS_WORDS: u16 = 26;
/// `error:28` Value word missing (`G10` without `L` or `P`).
pub const VALUE_WORD_MISSING: u16 = 28;
/// `error:29` Unsupported coordinate system (`G10 P` above 6).
pub const UNSUPPORTED_COORD_SYS: u16 = 29;
/// `error:30` `G53` outside `G0` and `G1`.
pub const G53_INVALID_MOTION_MODE: u16 = 30;
/// `error:33` Invalid target (a probe move to where the head is, an arc end off its circle).
pub const INVALID_TARGET: u16 = 33;
/// `error:32` A `G2` or `G3` without an axis word in the plane.
pub const NO_AXIS_WORDS_IN_PLANE: u16 = 32;
/// `error:34` An arc radius that cannot reach the end point.
pub const ARC_RADIUS_ERROR: u16 = 34;
/// `error:35` A `G2` or `G3` without an offset word in the plane.
pub const NO_OFFSETS_IN_PLANE: u16 = 35;
/// `error:36` Value words no command uses (`I J K R` outside an arc).
pub const UNUSED_WORDS: u16 = 36;
/// `error:37` `G43.1` with an axis other than Z.
pub const G43_DYNAMIC_AXIS_ERROR: u16 = 37;

/// `ALARM:4` Probe fail: the probe is not in the expected initial state.
pub const ALARM_PROBE_FAIL_INITIAL: u16 = 4;
/// `ALARM:5` Probe fail: no contact within the move (`G38.2` and `G38.4`).
pub const ALARM_PROBE_FAIL_CONTACT: u16 = 5;
/// `error:23` A G or M code with a fraction GRBL has not (`G59.1`, `G1.5`).
pub const COMMAND_VALUE_NOT_INTEGER: u16 = 23;
