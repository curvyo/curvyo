;hello_mill: a pocket with a rounded corner, then three holes
;T1: T1
;T2: T2
;Work zero: front left corner of the page, Z 0 on top of the material
;The machine must be in CNC mode, else stop the job
M453
G21 G90 G17 G94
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
G0 Z30
;Tool change: T2
M226
M3 S8000
G4 P3000
G0 Z5
G0 X15 Y15
G0 Z2
G1 Z-4 F150
G0 Z5
G0 X25
G0 Z2
G1 Z-4
G0 Z5
G0 X20 Y22
G0 Z2
G1 Z-4
G0 Z5
M5
G0 Z5
