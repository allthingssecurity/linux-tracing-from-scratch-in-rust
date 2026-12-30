# attach: sleepy runs, started by this demo's shell, not by khoji, and
# sleeps for two seconds; khoji attach joins it while it sleeps.
quietly 'echo "first note" > notes.txt'
show 'cat /proc/sys/kernel/yama/ptrace_scope'
./sleepy > /dev/null 2>&1 &
PID=$!
sleep 0.5
show "khoji attach $PID"
show "sudo khoji attach $PID"
wait
say 'sleepy --anyone allows any program of the same user to trace it'
./sleepy --anyone > /dev/null 2>&1 &
PID=$!
sleep 0.5
show "khoji attach $PID"
wait
