# probes: a kprobe where the kernel function do_sys_openat2 starts, with
# two of its arguments; then a uprobe where sum's add starts and returns.
# Each probe is one line of text; khoji takes it away at the end.
quietly 'echo "first note" > notes.txt'
show "sudo khoji kernel --kprobe 'do_sys_openat2 dfd=\$arg1:s32 path=+0(\$arg2):ustring' ./notes"
show 'sudo khoji kernel --uprobe add ./sum'
show 'sudo cat /sys/kernel/tracing/kprobe_events /sys/kernel/tracing/uprobe_events'
