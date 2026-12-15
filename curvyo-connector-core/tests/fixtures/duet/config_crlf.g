; config.g written for Curvyo's tests, not a vendor sample.
; Syntax: G-code lines, ";" starts a comment outside quotes.
G90                                  ; absolute coordinates
M550 P"Mill; the shop one"           ; a ; inside quotes is not a comment
N10 M92 X80.00 Y80.00 Z400.00            ; steps per mm
M203 X6000.00 Y6000.00 Z600.00       ; maximum speeds (mm/min)
M201 X500.00 Y500.00 Z100.00         ; accelerations (mm/s^2)
M566 X300.00 Y300.00 Z60.00          ; maximum instantaneous speed changes
M208 X0 Y0 Z0 S1                     ; one kind of axis limit
m208 x300 y200 z100 s0               ; the other kind
M98 P"macros/tools.g"                ; another file
M501                                 ; reads config-override.g
if exists(param.A)
  M203 X1000                         ; inside a block: never written
M906 X1000 Y1000 Z800                ; not a mapped code
