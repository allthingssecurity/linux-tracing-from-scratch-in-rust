# family: family starts two children (the first runs hello) and a thread.
# Without --follow khoji sees only family's own calls; with it, everyone's.
show 'khoji trace ./family 2>&1 | grep -E "clone|wait4|DONE"'
show 'khoji trace --follow ./family'
