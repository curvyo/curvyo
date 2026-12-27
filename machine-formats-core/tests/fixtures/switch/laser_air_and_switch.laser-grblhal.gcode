; Switches
; Machine: Laser
; 1 Cut
G21
G90
G17
M5
M3 S0
M5
M67 E2 Q40
G4 P0
(curvyo addon relay 100)
M3 S500
G1 X1.000 Y0.000 F600
M5
M67 E2 Q0
G4 P0
(curvyo addon relay 0)
