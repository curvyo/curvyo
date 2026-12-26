(stock_centre: two tools, a plate on the workpiece)
(T1: T1)
(T2: T2)
(Work zero: front left corner of the page, Z 0 on top of the material)
(Tool change needs a homed machine)
G21 G90 G17 G94
M3 S12000
G0 X0 Y0 Z5
G0 X10 Y10
G1 Z-1 F300
G1 X30 F600
G0 Z5
M5
G4 P3
G53 G0 Z-5
G53 G0 X-20 Y-30
(Tool change: T2. Fit the probe clip.)
M0
G0 X50 Y37.5
G91 G38.2 Z-40 F50
G90
G10 L20 P0 Z10
G53 G0 Z-5
(Remove the probe clip.)
M0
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
