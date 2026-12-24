(Curvyo CNC job: Slice 7)
(Tool: Drill 3 mm)
(Work zero: front left corner of the page, Z 0 on top of the material)
(Dwell P in milliseconds: UCCNC's default _Dwell in seconds unticked_)
G21 G90 G17 G94
G40 G49 G80
T1 M6
G43 H1
M3 S12000
G0 X0 Y0 Z5
G0 X30 Y110
G98 G83 X30 Y110 Z-6 R0.5 Q2 F300
X60 Y110
X90 Y110
G80
G0 Z5
M5
G0 Z5
M30
