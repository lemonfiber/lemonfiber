#include <arpa/inet.h>
#include <dirent.h>
#include <errno.h>
#include <net/if.h>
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
/* what one interface does with a packet to a far address, which dies on this machine where it is not refused:
   1 refused, 0 no way there, -1 let through or not told */
static int asked(int family, unsigned number) {
    struct sockaddr_in four = {.sin_family = AF_INET, .sin_port = htons(9)};
    struct sockaddr_in6 six = {.sin6_family = AF_INET6, .sin6_port = htons(9)};
    inet_pton(AF_INET, "192.0.2.1", &four.sin_addr);
    inet_pton(AF_INET6, "2001:db8:ffff::1", &six.sin6_addr);
    int hops = 1, s = socket(family, SOCK_DGRAM, 0);
    unsigned at = htonl(number);
    if (s < 0) return errno == EAFNOSUPPORT ? 0 : -1;
    int v4 = family == AF_INET, level = v4 ? IPPROTO_IP : IPPROTO_IPV6, said = -1;
    if (!setsockopt(s, level, v4 ? 50 : 76, &at, sizeof at) && !setsockopt(s, level, v4 ? IP_TTL : IPV6_UNICAST_HOPS, &hops, sizeof hops)) {
        if (sendto(s, "", 1, MSG_NOSIGNAL, v4 ? (void *)&four : (void *)&six, v4 ? sizeof four : sizeof six) >= 0) said = -1;
        else said = errno == EPERM ? 1 : errno == ENETUNREACH || errno == EADDRNOTAVAIL || errno == ENETDOWN ? 0 : -1;
    }
    close(s);
    return said;
}
static int shut(void) {
    DIR *all = opendir("/sys/class/net");
    struct dirent *one;
    int refused = 0, open = 0;
    while (all && (one = readdir(all))) {
        char path[300], kind[16] = "";
        snprintf(path, sizeof path, "/sys/class/net/%s/type", one->d_name);
        FILE *f = one->d_name[0] == '.' ? 0 : fopen(path, "r");
        if (!f) continue;
        if (fgets(kind, sizeof kind, f) && atoi(kind) == 1) {
            int four = asked(AF_INET, if_nametoindex(one->d_name)), six = asked(AF_INET6, if_nametoindex(one->d_name));
            refused += four == 1;
            open += four < 0 || six < 0;
        }
        fclose(f);
    }
    if (all) closedir(all);
    return refused > 0 && open == 0;
}
int main(int n, char **said) {
    struct timespec turn = {0, 5000000};
    for (int i = 0; i < 12000; i++) {
        if ((!atoi(said[1]) || up(atoi(said[1]))) && shut()) { fprintf(stderr, "gate: the guard holds, after %d turns\n", i); execvp(said[2], said + 2); perror("gate"); return 127; }
        nanosleep(&turn, 0);
    }
    fprintf(stderr, "gate: the guard did not hold within a minute\n");
    return 75;
}
