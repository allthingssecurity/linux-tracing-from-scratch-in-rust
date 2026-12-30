# proc: sleepy opens ~/lab/notes.txt and sleeps for two seconds. While it
# sleeps, its card in /proc is read: first with cat and ls, then by khoji look.
quietly 'echo "first note" > notes.txt'
./sleepy > /dev/null 2>&1 &
PID=$!
sleep 0.5 # time for sleepy to open the note and fall asleep
show "grep -E '^(Name|State|PPid|Threads|TracerPid):' /proc/$PID/status"
show "ls /proc/$PID/fd"
show "readlink /proc/$PID/fd/3"
show "khoji look $PID"
wait
