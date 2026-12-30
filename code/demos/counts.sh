# counts: how many system calls three programs make: empty, the same
# program built the usual way (empty-dynamic), and the system's true.
show 'khoji run ./empty 2>&1 | tail -n 1'
show 'khoji run ./empty-dynamic 2>&1 | tail -n 1'
show 'khoji run /usr/bin/true 2>&1 | tail -n 1'
