;Curvyo CNC job: Slice 7
;Tool: Drill 3 mm
;Work zero: front left corner of the page, Z 0 on top of the material
;The machine must be in CNC mode, else stop the job
M453
G21 G90 G17 G94
M3 S12000
G0 X0 Y0 Z5
G0 X30 Y110
G0 Z0.5
G1 Z-2 F300
G0 Z0.5
G0 Z-1.8
G1 Z-4
G0 Z0.5
G0 Z-3.8
G1 Z-6
G0 Z5
G0 X60
G0 Z0.5
G1 Z-2
G0 Z0.5
G0 Z-1.8
G1 Z-4
G0 Z0.5
G0 Z-3.8
G1 Z-6
G0 Z5
G0 X90
G0 Z0.5
G1 Z-2
G0 Z0.5
G0 Z-1.8
G1 Z-4
G0 Z0.5
G0 Z-3.8
G1 Z-6
G0 Z5
M5
G0 Z5
