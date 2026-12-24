(all_words: every word of the subset except the outputs)
(T1: T1)
(T2: T2)
(Work zero: front left corner of the page, Z 0 on top of the material)
(Dwell P in milliseconds: UCCNC's default _Dwell in seconds unticked_)
G21 G90 G17 G94
G40 G49 G80
G54
T1 M6
G43 H1
M3 S12000
M8
G4 P500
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
T2 M6
G43 H2
M3 S8000
G4 P3000
G0 Z5
G0 X10 Y10
G98 G81 X10 Y10 Z-5 R2 F300
X20 Y10
G80
G0 Z5
G0 X30 Y30
G98 G83 X30 Y30 Z-5 R2 Q1 F200
G80
G0 Z5
M5
G0 Z5
M30
