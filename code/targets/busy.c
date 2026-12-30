/* build: -O1 -fno-omit-frame-pointer -mno-omit-leaf-frame-pointer */
/* build on x86_64: -fstack-protector-all */
/* busy: works for 10 seconds of processor time: 7 in slow_sum, then 3 in
   fast_sum, both through add_up. */
#include <stdio.h>
#include <time.h>

/* The processor time this program has used so far, in seconds. */
double cpu_seconds(void) {
    struct timespec t;
    clock_gettime(CLOCK_PROCESS_CPUTIME_ID, &t);
    return t.tv_sec + t.tv_nsec / 1e9;
}

/* noinline: keep each function a function of its own, as written. */
__attribute__((noinline)) long add_up(long n) {
    long sum = 0;
    for (long i = 0; i < n; i++)
        sum += i ^ (sum >> 3);
    return sum;
}

/* Add up until the program has used `until` seconds of processor time. */
__attribute__((noinline)) long slow_sum(double until) {
    long total = 0;
    while (cpu_seconds() < until)
        total += add_up(100000);
    return total;
}

__attribute__((noinline)) long fast_sum(double until) {
    long total = 0;
    while (cpu_seconds() < until)
        total += add_up(100000);
    return total;
}

int main(void) {
    long total = slow_sum(7.0); /* from 0 to 7 seconds */
    total += fast_sum(10.0);    /* from 7 to 10 seconds */
    printf("busy: done (%s)\n", total ? "worked" : "no work");
    return 0;
}
