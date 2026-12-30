/* build: -O0 */
/* notes: prints the file ~/lab/notes.txt. */
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>

int main(void) {
    char path[4096];
    snprintf(path, sizeof path, "%s/lab/notes.txt", getenv("HOME"));
    int fd = open(path, O_RDONLY);
    if (fd < 0) {
        perror(path);
        return 1;
    }
    char text[100];
    long n;
    while ((n = read(fd, text, sizeof text)) > 0)
        write(1, text, n);
    close(fd);
    return 0;
}
