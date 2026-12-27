; laser_switch: a pin word and a hook output, also between burns
G21
G90
G17
M5
M4 S0
M64 P3
G0 X0.000 Y0.000
G1 X5.000 Y0.000 F6000 S500
G4 P0
(curvyo addon relay 0)
G0 X0.000 Y5.000
G1 X5.000 Y5.000
M5
M63 P3
