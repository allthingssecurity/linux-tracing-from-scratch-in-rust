/* build: -O0 */
/* letters: counts the letters of its own name with strlen, and prints them. */
#include <stdio.h>
#include <string.h>

int main(int argc, char **argv) {
    size_t n = strlen(argv[0]);
    printf("%s has %zu letters\n", argv[0], n);
    return argc - 1;
}
