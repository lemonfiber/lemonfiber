#include <arpa/inet.h>
#include <errno.h>
#include <stdio.h>
#include <string.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>
int main(int n, char **said) {
    struct sockaddr_in at = {.sin_family = AF_INET, .sin_port = htons(9)};
    struct timespec turn = {0, 5000000};
    inet_pton(AF_INET, "127.77.77.77", &at.sin_addr);
    int s = socket(AF_INET, SOCK_DGRAM, 0), told = -1;
    for (int i = 0; i < 12000; i++) {
        errno = 0;
        sendto(s, "", 1, MSG_NOSIGNAL, (struct sockaddr *)&at, sizeof at);
        if (errno != told) { told = errno; fprintf(stderr, "gate: %s\n", errno ? strerror(errno) : "no rule yet"); }
        if (errno == EPERM) { close(s); execvp(said[1], said + 1); perror("gate"); return 127; }
        nanosleep(&turn, 0);
    }
    fprintf(stderr, "gate: no sign within a minute\n");
    return 75;
}
