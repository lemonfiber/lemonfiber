#include <arpa/inet.h>
#include <dirent.h>
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>
/* 1 where the guard answers on its own port */
static int up(int port) {
    struct sockaddr_in at = {.sin_family = AF_INET, .sin_port = htons(port), .sin_addr.s_addr = htonl(INADDR_LOOPBACK)};
    int s = socket(AF_INET, SOCK_STREAM, 0), r = connect(s, (struct sockaddr *)&at, sizeof at);
    close(s);
    return r == 0;
}
/* 1 where every ethernet interface refuses a packet to a far address; one not refused dies on this machine */
static int shut(void) {
    struct sockaddr_in at = {.sin_family = AF_INET, .sin_port = htons(9)};
    inet_pton(AF_INET, "192.0.2.1", &at.sin_addr);
    DIR *all = opendir("/sys/class/net");
    struct dirent *one;
    int seen = 0, open = 0;
    while (all && (one = readdir(all))) {
        char path[300], kind[16] = "";
        snprintf(path, sizeof path, "/sys/class/net/%s/type", one->d_name);
        FILE *f = one->d_name[0] == '.' ? 0 : fopen(path, "r");
        if (!f) continue;
        if (fgets(kind, sizeof kind, f) && atoi(kind) == 1) {
            int s = socket(AF_INET, SOCK_DGRAM, 0), hops = 1;
            seen++;
            if (setsockopt(s, SOL_SOCKET, SO_BINDTODEVICE, one->d_name, strlen(one->d_name)) || setsockopt(s, IPPROTO_IP, IP_TTL, &hops, sizeof hops)) { perror("gate: asking"); open++; }
            else if (sendto(s, "", 1, MSG_NOSIGNAL, (struct sockaddr *)&at, sizeof at) >= 0 || errno != EPERM) open++;
            close(s);
        }
        fclose(f);
    }
    if (all) closedir(all);
    return seen > 0 && open == 0;
}
int main(int n, char **said) {
    struct timespec turn = {0, 5000000};
    for (int i = 0; i < 12000; i++) {
        if (up(atoi(said[1])) && shut()) { fprintf(stderr, "gate: the guard holds, after %d turns\n", i); execvp(said[2], said + 2); perror("gate"); return 127; }
        nanosleep(&turn, 0);
    }
    fprintf(stderr, "gate: the guard did not hold within a minute\n");
    return 75;
}
