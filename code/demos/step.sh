# step: add, one instruction at a time, beside its disassembly (objdump);
# then a watchpoint on total shows each write, and where it came from.
show 'objdump -d --no-show-raw-insn ./sum | sed -n "/<add>:/,/^$/p"'
show 'khoji debug --break add --step ./sum'
show 'khoji debug --watch total ./sum'
