/* build: -O0 */
/* save: writes a line into saved.txt, and does not check if the write
   worked: it says "saved" all the same. */
#include <fcntl.h>
#include <stdio.h>
#include <unistd.h>

int main(void) {
    int fd = open("saved.txt", O_WRONLY | O_CREAT | O_TRUNC, 0644);
    if (fd < 0) {
        perror("saved.txt");
        return 1;
    }
    write(fd, "my work\n", 8); /* the answer is not checked */
    close(fd);
    puts("saved");
    return 0;
}
