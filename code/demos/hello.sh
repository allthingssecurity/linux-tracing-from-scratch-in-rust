# hello: khoji trace shows each call hello makes, then the registers at the
# two stops of its write call.
show 'khoji trace ./hello'
show 'khoji trace --registers write ./hello 2>&1 | grep -e REGISTERS -e "CALL write"'
