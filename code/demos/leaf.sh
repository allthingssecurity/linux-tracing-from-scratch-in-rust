# leaf: add_up calls no other function (a leaf). Built as busy is, it makes
# a frame record like every other function; built without
# -mno-omit-leaf-frame-pointer (busy-noleaf), it does not, and the profile
# loses the function that called it: slow_sum and fast_sum are gone.
show 'objdump -d --no-show-raw-insn ./busy | grep -A2 "<add_up>:"'
show 'objdump -d --no-show-raw-insn ./busy-noleaf | grep -A2 "<add_up>:"'
cat /proc/sys/kernel/perf_event_paranoid > "$WORK/paranoid"
tidy_up() {
    sudo sysctl -q kernel.perf_event_paranoid="$(cat "$WORK/paranoid")"
    rm -f "$WORK/paranoid"
}
show 'sudo sysctl kernel.perf_event_paranoid=2'
show 'khoji profile ./busy'
show 'khoji profile ./busy-noleaf'
show "sudo sysctl kernel.perf_event_paranoid=$(cat "$WORK/paranoid")"
rm -f "$WORK/paranoid"
