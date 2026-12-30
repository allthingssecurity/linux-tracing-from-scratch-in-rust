# kernel: the kernel's own events for notes: its exec, each openat (entry
# and exit), and its end. Only root may use tracefs. Afterwards khoji's
# space in tracefs (instances/khoji) is gone again.
quietly 'echo "first note" > notes.txt'
show 'khoji kernel ./notes'
show 'sudo khoji kernel ./notes'
show 'sudo ls /sys/kernel/tracing/instances'
show 'sudo wc -l /sys/kernel/tracing/available_events'
show 'sudo wc -l /sys/kernel/tracing/available_filter_functions'
