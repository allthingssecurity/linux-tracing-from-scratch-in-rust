# lib: the calls into the C library, from khoji lib and from ltrace. strlen
# goes to a function with no name: an IFUNC. sum's printf became __printf_chk.
# (setarch -R runs ltrace with address randomization off, as khoji runs programs.)
quietly 'echo "first note" > notes.txt'
show 'khoji lib ./hello'
show 'setarch -R ltrace ./hello'
show 'khoji lib ./letters'
show 'setarch -R ltrace ./letters'
show 'khoji lib ./sum'
show 'khoji lib ./notes'
show 'setarch -R ltrace ./notes'
