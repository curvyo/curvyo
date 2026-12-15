# Duet config.g fixtures (specs/3q0n slice 10c)

`config.g`, `config_changed.g` and `config_crlf.g` are **written for Curvyo** in the syntax the
RepRapFirmware documentation describes; no line is copied from a vendor sample `config.g`. The
codes (`M92`, `M201`, `M203`, `M208`, `M566`, `M98`, `M501`) and their letters are facts about the
G-code dictionary, the values are made up.

Syntax source: RepRapFirmware G-code dictionary and "G-code meta commands"
(https://docs.duet3d.com/User_manual/Reference/Gcodes and
https://docs.duet3d.com/User_manual/Reference/Gcode_meta_commands), as remembered, not fetched
while building, so every statement about the syntax is **unverified** until the machine
simulator (issue 58) shows it. The rules the fixtures exercise: `;` starts a comment outside a
quoted string, several parameters per line, lower-case letters, a leading `N<number>`, `M98 P"..."`
and `M501` as includes, `if` blocks by indentation; `M208` has two lines (the `S` word says which
limit).

Curvyo's own choices (Proposals): a code that stands on two lines makes every row of both read-only;
a line with a checksum, inside an `if` or `while` block, or with a word that is not a plain
number is never written; `M208` carries its `S` word in the key (`duet:M208S1.X`).

`config_changed.g` is `config.g` with `M92 X` (on the `N10` line) set to `80.50` and `M201 X` set to `450` (only the value bytes change; the comment columns move by the length difference). `config_crlf.g` is `config.g` with CRLF line ends.
