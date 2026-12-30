# filter: the seccomp filter khoji writes for --filter openat,close, in words;
# then family followed through a filter for write: khoji also needs the calls
# in which programs wait (to keep the order of lines the same), but it shows
# only the writes.
quietly 'echo "first note" > notes.txt'
show 'khoji trace --filter openat,close --show-filter ./notes'
show 'khoji trace --follow --filter write ./family'
