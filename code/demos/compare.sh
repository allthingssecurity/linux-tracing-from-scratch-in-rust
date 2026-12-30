# compare: strace and khoji trace notes; then the names of hello's calls,
# from both, compared line by line (setarch -R runs strace with address
# randomization off, as khoji runs its programs).
quietly 'echo "first note" > notes.txt'
show 'strace -e trace=openat,read,write,close ./notes > /dev/null'
show 'khoji trace ./notes 2>&1 > /dev/null | grep -E "CALL (openat|read|write|close)"'
show 'setarch -R strace ./hello 2>&1 > /dev/null | grep -o "^[a-z_0-9]*(" > strace.txt'
show 'khoji trace ./hello 2>&1 > /dev/null | grep -o "CALL [a-z_0-9]*(" | cut -c 6- > khoji.txt'
show 'diff strace.txt khoji.txt && echo "the same $(wc -l < khoji.txt) calls, in the same order"'
quietly 'rm -f strace.txt khoji.txt'
