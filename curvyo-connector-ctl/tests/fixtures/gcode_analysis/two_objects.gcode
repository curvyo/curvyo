; Synthetic patch sheet for the analysis golden (specs/0174): two objects whose scan rows
; sit on different grids (0.1 mm pitch, the second offset 0.037 mm), S0 leads, a row that
; drifts in Y, and one line in inches that is not read.
G21
G90
M4 S0
G0 X0.000 Y0.050
G1 X1.000 F1000 S0
G1 X3.000 S800
G1 X4.000 S0
G0 X5.000
G1 X6.000 S0
G1 X6.040 S800
G1 X7.000 S800
G1 X8.000 S0
G0 X8.000 Y0.150
G1 X7.000 S0
G1 X5.000 S800
G1 X4.000 S0
G0 X4.000 Y0.237
G1 X3.000 F20000 S0
G1 X2.200 S800
G1 X2.000 Y0.249 S800
G1 X1.000 S0
G0 X1.000 Y0.337
G1 X2.000 S0
G1 X3.000 S800
G1 X4.000 S0
G20
G1 X5.000 Y0.337
M5
G0 X0.000 Y0.000
