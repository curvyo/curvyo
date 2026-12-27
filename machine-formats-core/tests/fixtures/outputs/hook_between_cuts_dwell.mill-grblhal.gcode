(hook_between_cuts_dwell: a hook output between two cuts with a dwell and a pa)
(Tool: not named)
(Work zero: front left corner of the page, Z 0 on top of the material)
G21 G90 G17 G94
G40 G49 G80
T1 M6
M3 S12000
G0 X0 Y0 Z5
G1 X5 F300
G4 P2
G4 P0
(curvyo addon relay 0)
M0
G1 X10
M5
G0 Z5
M30
