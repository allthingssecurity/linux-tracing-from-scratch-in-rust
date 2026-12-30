# profile: busy works for 10 seconds of processor time: 7 in slow_sum, then
# 3 in fast_sum. Ubuntu lets no one but root use perf events
# (perf_event_paranoid 4), so khoji is refused; the demo sets 2 (your own
# programs, not the kernel), profiles, and puts the old value back.
show 'cat /proc/sys/kernel/perf_event_paranoid'
show 'khoji profile ./busy'
cat /proc/sys/kernel/perf_event_paranoid > "$WORK/paranoid"
tidy_up() {
    sudo sysctl -q kernel.perf_event_paranoid="$(cat "$WORK/paranoid")"
    rm -f "$WORK/paranoid" busy.svg
}
show 'sudo sysctl kernel.perf_event_paranoid=2'
show 'khoji profile --svg busy.svg ./busy'
show 'file busy.svg'
if [ -n "$TIME" ]; then
    say 'three runs with exact counts, to see how much they wobble'
    for i in 1 2 3; do show 'khoji profile --exact ./busy'; done
fi
show "sudo sysctl kernel.perf_event_paranoid=$(cat "$WORK/paranoid")"
rm -f "$WORK/paranoid" busy.svg
