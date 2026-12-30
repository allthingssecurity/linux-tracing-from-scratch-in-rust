# record: a stand-in for an AI agent (the bash script ~/lab/agent) and its
# whole family: every program it ran, the files they opened, the
# connection it tried. System files (libraries and such) are only counted.
quietly 'echo "first note" > notes.txt'
quietly "cp '$CODE/lab/agent' agent"
show 'cat agent'
show 'khoji record ./agent'
quietly 'rm -f summary.txt agent'
