/* build: -O1 -fno-omit-frame-pointer */
/* sum: adds 2 and 2, and gets 5. The loop runs once too often. */
#include <stdio.h>

volatile long total; /* volatile: kept in memory, where a watchpoint sees it */

long add(long a, long b) {
    total = a;
    for (long i = 0; i <= b; i++) /* the bug: <= runs b + 1 times */
        total = total + 1;
    return total;
}

int main(void) {
    long answer = add(2, 2);
    printf("2 + 2 = %ld\n", answer);
    return 0;
}
