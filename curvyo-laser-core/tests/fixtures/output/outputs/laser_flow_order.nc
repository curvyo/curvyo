; Curvyo job: Laser 1
; Machine: Diode 10 W
; 1 Cut 1
; 2 Cut 2
; 3 Cut 3
G21
G90
G17
M5
M4 S0
G4 P0
(curvyo addon air 40)
G4 P0
(curvyo addon relay 100)
G0 X20.000 Y100.000
G1 X80.000 Y100.000 F600 S500
G4 P0
(curvyo addon relay 0)
G4 P0
(curvyo addon relay 60)
G0 X80.000 Y150.000
G1 X20.000 Y150.000
G4 P0
(curvyo addon relay 0)
G0 X20.000 Y200.000
G1 X80.000 Y200.000
M5
G0 X0.000 Y0.000
