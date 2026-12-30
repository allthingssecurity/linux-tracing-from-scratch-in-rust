/* build: -O1 -fno-omit-frame-pointer */
/* busy-noleaf: busy, built without -mno-omit-leaf-frame-pointer: add_up,
   which calls no function (a leaf), makes no frame record. */
#include "busy.c"
