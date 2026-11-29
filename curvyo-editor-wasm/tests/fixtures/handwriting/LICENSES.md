# Handwriting fixtures: sources and licences

The strokes in these files are written by `tests/handwriting/fixtures.rs` (`generate_fixtures`,
run on purpose) from the single-line faces the app ships in `frontend/public/fonts/`: each glyph
subpath is one pen-down run, laid out with `curvyo-text-core` at a capital height of 6 mm, with a
fixed-seed wobble (slant -10 to +15 degrees, baseline wander 0.1 H, spacing 0.8 to 1.2, stroke
start jitter, stroke order). The texts are written for these tests.

| File | Face | Licence | Counted in the CER |
|---|---|---|---|
| `ems-allure.json` | EMS Allure (Sheldon B. Michaels, derived from Allura by Rob Leuschke, TypeSETit) | SIL Open Font License 1.1 (`frontend/public/fonts/ems-allure/OFL.txt`) | yes |
| `ems-readability.json` | EMS Readability (Sheldon B. Michaels, derived from Source Sans Pro Light) | SIL Open Font License 1.1 (`frontend/public/fonts/ems-readability/OFL.txt`) | yes |
| `hershey-sans-1.json` | Hershey Sans 1 | Hershey fonts licence, see the acknowledgement in `frontend/public/fonts/hershey-sans-1/NOTICE.txt` | yes |
| `hershey-script-1.json` | Hershey Script 1 | Hershey fonts licence, see `frontend/public/fonts/hershey-script-1/NOTICE.txt` | no (cursive diagnostic) |

The Hershey fonts were originally created by Dr. A. V. Hershey at the U.S. National Bureau of
Standards. `baseline` holds the recorded CER the quality guard compares with.
