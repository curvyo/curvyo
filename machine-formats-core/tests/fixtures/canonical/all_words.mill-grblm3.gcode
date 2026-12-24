(all_words: every word of the subset except the outputs)
(T1: T1)
(T2: T2)
(Work zero: front left corner of the page, Z 0 on top of the material)
G21 G90 G17 G94
G54
M3 S12000
M8
G4 P0.5
G0 X0 Y0 Z5
G0 X1 Y1
G1 X10 Y0 Z-1 F600
G2 X20 Y0 I5 J0
G3 X30 Y0 I5 J0
M0
M9
G0 Z5
M5
M4 S9000
M7
G0 X5 Y5
M9
M5
G0 Z30
(Tool change: T2)
M0
M3 S8000
G4 P3
G0 Z5
G0 X10 Y10
G0 Z2
G1 Z-5 F300
G0 Z5
G0 X20
G0 Z2
G1 Z-5
G0 Z5
G0 X30 Y30
G0 Z2
G1 Z-1 F200
G0 Z2
G0 Z-0.8
G1 Z-2
G0 Z2
G0 Z-1.8
G1 Z-3
G0 Z2
G0 Z-2.8
G1 Z-4
G0 Z2
G0 Z-3.8
G1 Z-5
G0 Z5
M5
G0 Z5
M30
