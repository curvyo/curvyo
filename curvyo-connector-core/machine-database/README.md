# Open machine database

**One shared, public-domain list of laser cutters, CNC mills and other maker machines. Every value
comes with the vendor document it was taken from.**

[Browse it](https://curvyo.org/machines/) · [Entry format](SCHEMA.md) · [Contribute](#add-a-machine) ·
[Use it in your program](#use-the-data) · [CC0 1.0](LICENSE)

---

## An invitation to every maker tool

If you build **[PewPew Studio](https://pewpew-studio.com/), RayForge, LightBurn, LaserGRBL, xTool Creative Space, gSender, Candle,
UGS, bCNC, CNCjs, Kiri:Moto**, or any other program that drives a laser, cutter or mill: please use this
database. Fork it, vendor it, mirror it, bundle it, rename it or read it straight from here, whichever
suits you. You don't need to ask, credit us or tell us.

Every program today keeps its own list of machines, and every list has gaps and errors. Kept together in
one place, each machine has to be entered and checked only once, and every program benefits. If you
already have such a list and want to merge it in, a pull request or an issue is very welcome. We'll help
with the format.

Curvyo started this database, but it does not belong to Curvyo. It is not affiliated with any of the
programs or vendors named here. They are named only as an invitation.

## What's inside

```text
data/machines/<id>.toml    one machine per file: kind, controller, work area, laser or spindle facts, connection
SCHEMA.md                  the entry format (schema 1) and the rules for sources
scripts/check.py           checks every entry; standard library only
scripts/lightburn.py       LightBurn device files in and out (.lbdev, .lbzip)
CONTRIBUTING.md            the terms: CC0 for every contribution, signed-off commits (DCO)
```

A small entry:

```toml
schema = 1
id     = "creality-falcon2-22w"
name   = "Creality Falcon2 22W"
vendor = "Creality"

[[sources]]
id    = "manual"
title = "Creality Falcon2 (12W/22W/40W) User Manual, Creality Wiki"
url   = "https://wiki.creality.com/en/laser-engraver/falcon2/user-manual"

[machine]
kind       = { v = "laser", src = "manual", at = "Parameters: Laser Source" }
controller = { v = "grbl",  src = "manual", at = "Notes: GRBL configuration parameters" }
work_area  = { v = [400, 415], src = "manual", at = "Parameters: Engraving Area" }
```

Every value is `{ v, src, at }`: the value, the source it comes from, and where in that source. If a value
is not in a vendor document, it is not in the entry. We never guess.

**Any controller.** GRBL, grblHAL, FluidNC, LinuxCNC, Mach3/4, MASSO, Redline, Ruida and more: the list of
controller names is in [SCHEMA.md](SCHEMA.md#controllers), and a new one is added in the same pull request.
LightBurn device files exist only for GRBL lasers.

**Placeholders.** A machine we know exists but can't yet fill from vendor documents is kept as a
placeholder: `status = "placeholder"` and a `note` on what is missing and why. So everyone can see where
things stand, and anyone with the manual can complete it. Programs should show a placeholder as "known,
not yet described" and never drive a machine from it.

## Use the data

**Download.** [curvyo.org/machines](https://curvyo.org/machines/) lists every machine. Each one can be
downloaded as TOML or as a LightBurn device file (`.lbzip` for LightBurn 2, `.lbdev` for 1.x). There is
also one file with all the lasers.

**Clone or pin.** `git clone https://github.com/curvyo/machine-database`. Releases will be tags `v1`,
`v2`, ...; pin one in your build, so your users don't depend on a network at run time.

**Read it.** Entries are plain TOML, so every language can read them:

```python
import tomllib, pathlib
for path in pathlib.Path("data/machines").glob("*.toml"):
    m = tomllib.loads(path.read_text())
    print(m["name"], m["machine"]["work_area"]["v"])
```

```rust
// toml = "0.8", serde = { version = "1", features = ["derive"] }
let entry: toml::Table = std::fs::read_to_string(path)?.parse()?;
let area = &entry["machine"]["work_area"]["v"];
```

**LightBurn.** Export every laser entry as a LightBurn bundle, or draft entries from a vendor's LightBurn
profile:

```sh
python3 -I scripts/lightburn.py export data/machines/*.toml -o all-lasers.lbzip   # or .lbdev for LightBurn 1.x
python3 -I scripts/lightburn.py import vendor-profile.lbzip --vendor Acme --url https://acme.example/l10.lbzip
```

Keep the schema rules in your fork: every value has a source, nothing is guessed. If you do, entries can
move back and forth between forks without loss.

## Add a machine

You don't need to be a programmer. If you have a machine and its manual, you can add it.

**Easiest: open an issue.** Name the machine and link the vendor's manual, datasheet or product page.
Someone will turn it into an entry.

**Better: a pull request.**

1. Fork this repository and copy an existing entry of the same kind in `data/machines/` to
   `<vendor>-<model>.toml` (lower case, `a-z 0-9 -`).
2. Fill in what the vendor states, each value with its `src` and the page or section in `at`. Leave out
   what the vendor does not state. [SCHEMA.md](SCHEMA.md) lists every field.
3. Sources: the vendor's own manual, datasheet, product page or published LightBurn profile, or the same
   manual on manualslib or manuals.plus. Your own measurement of your own machine counts too, as source
   `own`. Never store the manual file itself in the repository; link to it.
4. Check it (Python 3.11 or later, nothing to install):
   ```sh
   python3 -I scripts/check.py
   python3 -I -m unittest discover -s tests
   ```
5. Commit with a sign-off and open a pull request:
   ```sh
   git commit -s -m "feat: Acme L10 10 W"
   ```
   `-s` adds `Signed-off-by: Your Name <you@example.com>`. It confirms the
   [Developer Certificate of Origin](https://developercertificate.org/) and that your contribution is
   released under CC0 (see [CONTRIBUTING.md](CONTRIBUTING.md)). CI checks the sign-off and the entry.
   Forgot it? `git rebase --signoff origin/main`, then `git push --force-with-lease`.

Found a wrong value? Fix it in a pull request with the source that shows the right one, or open an issue.
Corrections are just as valuable as new machines.

## No rights reserved

Machine parameters are facts: a work area, a controller, a baud rate. We don't think facts like these are
creative enough to deserve copyright protection, and we don't claim any. To make sure nobody can claim
it either, the whole database is dedicated to the public domain under
[CC0 1.0 Universal](LICENSE). That includes copyright and the EU database right, as far as the law
allows. Contributions come in under the same terms.

## Disclaimer

The data is collected with care from vendor documents, but **it is provided as is, without any warranty,
and we accept no liability for its correctness, completeness or fitness for any purpose**, as far as the
law allows. Vendors change machines and manuals; documents contain errors; transcriptions too.

Entries describe what a machine is built with. **They are not safety limits.** Check every value against
your own machine and its manual before you rely on it. The controller's own settings decide what a
machine may do. Lasers and spindles can cause fire, burns and eye injuries whatever any database says.
