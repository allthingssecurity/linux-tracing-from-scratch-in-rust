/* build: -O0 -pthread */
/* family: starts two children, one after the other, then a thread. */
#include <pthread.h>
#include <sys/wait.h>
#include <unistd.h>

static void *work(void *arg) {
    write(1, "thread\n", 7);
    return arg;
}

int main(void) {
    pid_t first = fork();
    if (first == 0) { /* the first child runs hello */
        execl("./hello", "hello", (char *)0);
        _exit(127);
    }
    waitpid(first, 0, 0);
    pid_t second = fork();
    if (second == 0) { /* the second child writes a line itself */
        write(1, "child\n", 6);
        _exit(0);
    }
    waitpid(second, 0, 0);
    pthread_t thread;
    pthread_create(&thread, 0, work, 0);
    pthread_join(thread, 0);
    write(1, "family done\n", 12);
    return 0;
}
