# Smoothieware config fixtures (specs/3q0n slice 10b)

`config.txt`, `config_crlf.txt` and `config_changed.txt` are **written for Curvyo** in the syntax
the Smoothieware documentation describes; no line is copied from a vendor sample configuration.
Key names (`alpha_steps_per_mm`, `default_feed_rate`, `junction_deviation`, ...) are facts about
the format, the values are made up.

Syntax source: Smoothieware documentation, "Configuring Smoothie"
(https://smoothieware.org/configuring-smoothie), the config file section, and the pages of the
configuration options. Not fetched while building; read from the documentation as remembered, so
every statement about the syntax is **unverified** until the machine simulator (issue 58) shows
it. The rules the fixtures exercise: one `key value` per line, blanks between them, `#` starts a
comment on its own line or after the value (a trailing comment is documented syntax and stays
byte for byte when the value is written); a commented-out key is no key.

Curvyo's own choices (Proposals): a key that stands twice and a value with a blank in it are
read-only; pin keys (`alpha_step_pin 2.0`) read like numbers but are never mapped, so they are
read-only.

`config_changed.txt` is `config.txt` with `alpha_steps_per_mm` set to `80.5` and `acceleration`
set to `2500` (the comment columns move by the length difference, nothing else changes).
`config_crlf.txt` is `config.txt` with CRLF line ends.
