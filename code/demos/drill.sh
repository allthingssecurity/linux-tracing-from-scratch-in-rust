# drill: save writes a line and says "saved", without checking the write.
# khoji makes the write fail as if the disk were full (ENOSPC): save still
# says "saved", and the file is empty. Then sh asks for its own pid
# (getpid) to print $$, and khoji changes the answer to 42.
quietly 'rm -f saved.txt'
show './save; cat saved.txt'
show 'khoji trace --filter openat,write,close --fail write=ENOSPC ./save 2>&1 | grep -v ld.so.cache | grep -v libc.so'
show 'wc -c saved.txt'
show 'sh -c '"'"'echo $$'"'"''
show 'khoji trace --filter getpid --answer getpid=42 sh -c '"'"'echo $$'"'"''
quietly 'rm -f saved.txt'
