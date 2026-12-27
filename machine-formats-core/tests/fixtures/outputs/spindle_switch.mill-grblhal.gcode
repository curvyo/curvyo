(spindle_switch: a pin word, a hook output and a marker between rapids)
(Tool: not named)
(Work zero: front left corner of the page, Z 0 on top of the material)
G21 G90 G17 G94
G40 G49 G80
T1 M6
M3 S12000
G0 X0 Y0 Z5
M64 P3
G0 X10 Y10
G1 Z-1 F300
G1 X30
G0 Z5
G4 P0
(curvyo addon relay 0)
G0 X5 Y5
G4 P0
(curvyo addon light 100)
G0 X0 Y0
M5
G0 Z5
M30
