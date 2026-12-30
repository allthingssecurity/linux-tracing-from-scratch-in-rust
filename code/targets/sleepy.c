/* build: -O0 */
/* sleepy: opens ~/lab/notes.txt, sleeps for two seconds, then prints the note. */
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

int main(int argc, char **argv) {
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
