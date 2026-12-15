# LinuxCNC INI fixtures (specs/3q0n slice 10a)

`sample.ini`, `sample_changed.ini`, `sample.diff` and the CRLF copies are **written for Curvyo**
in the syntax the LinuxCNC documentation describes; no line is copied from a LinuxCNC sample
configuration (those are GPL). Section and key names (`[TRAJ]`, `[JOINT_0]`, `[AXIS_X]`,
`[SPINDLE_0]`, `MAX_VELOCITY`, ...) are facts about the format, the values are made up.

Syntax source: LinuxCNC documentation, "INI configuration"
(https://linuxcnc.org/docs/html/config/ini-config.html), read 2026-12-15. The page carries no
licence statement in the text that was fetched; nothing of its wording is reproduced here. The
rules the fixtures exercise: `#` and `;` start a comment line, never an inline comment (a `#`
after a value is part of the value); the value is everything from the first non-blank character
after `=`; a trailing backslash continues a value; `#INCLUDE <file>` pulls in another file.

Curvyo's own choices (Proposals, not from the page): a key that stands twice and a continued
value are read-only; names are read upper case; a key outside a section or without `=` has no
row.

`sample.ini` holds, on purpose: both comment marks, blank lines, an `#INCLUDE`, spaces around
`=`, a lower-case key, a value with a `#`, trailing blanks, a repeated key, a continued value.
`sample_changed.ini` is `sample.ini` with `[JOINT_0] MAX_VELOCITY` set to `40` and
`[TRAJ] MAX_LINEAR_VELOCITY` set to `55.5`; `sample.diff` is their unified diff.
`*_crlf.ini` are the same with CRLF line ends.
