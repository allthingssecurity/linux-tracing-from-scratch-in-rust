# slow: onebyte copies 100,000 bytes one at a time, as dd bs=1 does:
# 100,000 reads and 100,000 writes. Under khoji every call stops the
# program twice; with a filter that names only openat, it stops at the two
# openat calls alone. (./run time slow shows how long each command takes.)
show './onebyte'
show 'khoji trace ./onebyte 2>&1 | tail -n 1'
show 'khoji trace ./onebyte 2>&1 | grep -c "CALL openat"'
show 'khoji trace --filter openat ./onebyte 2>&1 | tail -n 1'
