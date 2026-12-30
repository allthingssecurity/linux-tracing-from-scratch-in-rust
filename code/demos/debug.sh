# debug: sum says 2 + 2 = 5. A breakpoint where add starts shows its
# arguments in x0 and x1, and the frames: who called add, and who called them.
show './sum'
show 'khoji debug --break add ./sum'
show 'khoji debug --break main ./sum'
