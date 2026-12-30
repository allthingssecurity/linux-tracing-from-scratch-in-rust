/* build: -O0 */
/* onebyte: copies 100,000 bytes from /dev/zero to /dev/null one at a time,
   as dd bs=1 count=100000 does: 100,000 reads and 100,000 writes. */
#include <fcntl.h>
#include <unistd.h>

int main(void) {
    int from = open("/dev/zero", O_RDONLY);
    int to = open("/dev/null", O_WRONLY);
    char byte;
    for (int i = 0; i < 100000; i++) {
        read(from, &byte, 1);
        write(to, &byte, 1);
    }
    return 0;
}
