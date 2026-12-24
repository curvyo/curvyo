(hello_mill: a pocket with a rounded corner, then three holes)
(T1: T1)
(T2: T2)
(Work zero: front left corner of the page, Z 0 on top of the material)
(Dwell P in milliseconds: UCCNC's default _Dwell in seconds unticked_)
G21 G90 G17 G94
G40 G49 G80
T1 M6
G43 H1
M3 S12000
G0 X0 Y0 Z5
G0 X10 Y10
G1 Z-1 F300
G1 X30 F600
G1 Y25
G2 X25 Y30 I-5 J0
G1 X10
G1 Y10
G0 Z5
M5
T2 M6
G43 H2
M3 S8000
G4 P3000
G0 Z5
G0 X15 Y15
G98 G81 X15 Y15 Z-4 R2 F150
X25 Y15
X20 Y22
G80
G0 Z5
M5
G0 Z5
M30
