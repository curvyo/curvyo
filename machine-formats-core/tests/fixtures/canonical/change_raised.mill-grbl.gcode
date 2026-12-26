(change_raised: two tools, the second change raised)
(T1: T1)
(T2: T2)
(Work zero: front left corner of the page, Z 0 on top of the material)
(Tool change needs a homed machine)
G21 G90 G17 G94
G49
G53 G0 Z-5
G53 G0 X-60 Y-20
G53 G0 X-30 Y-40
G91 G38.2 Z-40 F50
G90
G53 G0 Z-5
(Set Z again: no tool length offset)
M0
G0 X10 Y10
G0 Z5
M3 S12000
G1 Z-1 F300
G1 X30 F600
G0 Z5
M5
G4 P3
G53 G0 Z-3
G53 G0 X-100 Y-20
G53 G0 Z-30
M8
G4 P0.5
(Tool is out of the holder: T1)
M0
G53 G0 Z-3
G53 G0 X-120 Y-20
G53 G0 Z-30
M9
G4 P0.5
(Tool is in the holder: T2)
M0
G53 G0 Z-3
G53 G0 X-60 Y-20
G53 G0 X-30 Y-40
G91 G38.2 Z-42 F50
G90
G53 G0 Z-3
(Set Z again: no tool length offset)
M0
G53 G0 X-60 Y-20
M3 S8000
G4 P3
G0 X10 Y10
G0 Z5
G1 Z-1 F300
G1 X30 F600
G0 Z5
M5
G0 Z5
M30
