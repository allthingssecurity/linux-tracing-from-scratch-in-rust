/* build: -O1 -static */
/* empty: a program that does nothing at all. Built "static": everything it
   needs of the C library is copied into it, so nothing is loaded at start. */
int main(void) {
    return 0;
}
