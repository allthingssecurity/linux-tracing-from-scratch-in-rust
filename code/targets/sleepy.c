/* build: -O0 */
/* sleepy: opens ~/lab/notes.txt, sleeps for two seconds, then prints the note. */
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/prctl.h>
#include <unistd.h>

int main(int argc, char **argv) {
    /* With --anyone, any program of the same user may trace this one (chapter 4). */
    if (argc > 1 && strcmp(argv[1], "--anyone") == 0)
        prctl(PR_SET_PTRACER, PR_SET_PTRACER_ANY);
    char path[4096];
    snprintf(path, sizeof path, "%s/lab/notes.txt", getenv("HOME"));
    int fd = open(path, O_RDONLY);
    sleep(2);
    char text[100];
    long n = read(fd, text, sizeof text);
    if (n > 0)
        write(1, text, n);
    close(fd);
    return 0;
}
