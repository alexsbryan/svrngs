// SPDX-License-Identifier: AGPL-3.0-or-later
#define WIN32_LEAN_AND_MEAN
#define _WIN32_WINNT 0x0A00
#include <winsock2.h>
#include <ws2tcpip.h>
#include <windows.h>
#include <iphlpapi.h>
#include <tlhelp32.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef union { SOCKADDR sa; SOCKADDR_IN v4; SOCKADDR_IN6 v6; } Address;
typedef struct { void *data; DWORD cap; } Buffer;
typedef struct { unsigned rows, own; long long stamp; } Match;
typedef struct { SOCKET s; Address addr; int len; } Bound;

static void die(const char *step, DWORD err) {
    fprintf(stderr, "could-not-judge %s error=%lu\n", step, err);
    exit(2);
}

static SOCKET sock(int af, int kind, int option) {
    SOCKET s = socket(af, kind, 0);
    int on = 1;
    if (s == INVALID_SOCKET ||
        (af == AF_INET6 && setsockopt(s, IPPROTO_IPV6, IPV6_V6ONLY, (const char *)&on, sizeof on)) ||
        (option && setsockopt(s, SOL_SOCKET, option, (const char *)&on, sizeof on)))
        die("socket/setsockopt", (DWORD)WSAGetLastError());
    return s;
}

static Bound bound(int af, int kind, int option) {
    Bound b = {0};
    b.s = sock(af, kind, option);
    if (af == AF_INET) {
        b.addr.v4.sin_family = AF_INET;
        b.addr.v4.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
        b.len = sizeof b.addr.v4;
    } else {
        b.addr.v6.sin6_family = AF_INET6;
        b.addr.v6.sin6_addr = in6addr_loopback;
        b.len = sizeof b.addr.v6;
    }
    if (bind(b.s, &b.addr.sa, b.len) || getsockname(b.s, &b.addr.sa, &b.len))
        die("bind loopback port 0", (DWORD)WSAGetLastError());
    return b;
}

static DWORD port(Bound b) {
    return ntohs(b.addr.sa.sa_family == AF_INET ? b.addr.v4.sin_port : b.addr.v6.sin6_port);
}

static DWORD table(Buffer *b, int af, int tcp, int module) {
    for (int n = 0; n < 8; ++n) {
        DWORD size = b->cap;
        DWORD rc = tcp ? GetExtendedTcpTable(b->data, &size, FALSE, (ULONG)af,
                            module ? TCP_TABLE_OWNER_MODULE_ALL : TCP_TABLE_OWNER_PID_ALL, 0)
                       : GetExtendedUdpTable(b->data, &size, FALSE, (ULONG)af,
                            module ? UDP_TABLE_OWNER_MODULE : UDP_TABLE_OWNER_PID, 0);
        if (rc != ERROR_INSUFFICIENT_BUFFER || size <= b->cap) return rc;
        void *data = realloc(b->data, size);
        if (!data) die("allocate table", ERROR_OUTOFMEMORY);
        *b = (Buffer){data, size};
    }
    return ERROR_INSUFFICIENT_BUFFER;
}

static Match snapshot(int af, int tcp, int m, DWORD local, DWORD remote, DWORD pid, const char *phase) {
    Buffer b = {0};
    Match hit = {0};
    DWORD rc = table(&b, af, tcp, m);
    if (rc) {
        printf("could-not-judge %s af=%d tcp=%d module=%d table-error=%lu\n", phase, af, tcp, m, rc);
        if (!m) exit(2);
        free(b.data);
        return hit;
    }
    // SDK offsetof is required: the first row can be padded past the count.
#define SCAN(T, LOCAL, REMOTE, STATE, STAMP) do { \
        const T *t = b.data; size_t offset = offsetof(T, table); \
        if (b.cap < offset || t->dwNumEntries > (b.cap - offset) / sizeof t->table[0]) \
            die("invalid table size", ERROR_INVALID_DATA); \
        for (DWORD i = 0; i < t->dwNumEntries; ++i) { \
            if (!(LOCAL) || ntohs((u_short)t->table[i].dwLocalPort) != local || (remote && !(REMOTE))) continue; \
            DWORD owner = t->table[i].dwOwningPid; long long stamp = STAMP; \
            printf("row %s af=%d tcp=%d module=%d pid=%lu expected=%lu state=%lu stamp=%lld\n", \
                   phase, af, tcp, m, owner, pid, (DWORD)(STATE), stamp); \
            ++hit.rows; if (owner == pid) { ++hit.own; hit.stamp = stamp; } \
        } \
    } while (0)
#define V4 (t->table[i].dwLocalAddr == htonl(INADDR_LOOPBACK))
#define V6 (memcmp(t->table[i].ucLocalAddr, &in6addr_loopback, 16) == 0)
#define RP (ntohs((u_short)t->table[i].dwRemotePort) == remote)
#define R4 (RP && t->table[i].dwRemoteAddr == htonl(INADDR_LOOPBACK))
#define R6 (RP && memcmp(t->table[i].ucRemoteAddr, &in6addr_loopback, 16) == 0)
#define STATE t->table[i].dwState
#define STAMP t->table[i].liCreateTimestamp.QuadPart
    if (af == AF_INET && tcp && m) SCAN(MIB_TCPTABLE_OWNER_MODULE, V4, R4, STATE, STAMP);
    else if (af == AF_INET && tcp) SCAN(MIB_TCPTABLE_OWNER_PID, V4, R4, STATE, 0);
    else if (af == AF_INET && m) SCAN(MIB_UDPTABLE_OWNER_MODULE, V4, 0, 0, STAMP);
    else if (af == AF_INET) SCAN(MIB_UDPTABLE_OWNER_PID, V4, 0, 0, 0);
    else if (tcp && m) SCAN(MIB_TCP6TABLE_OWNER_MODULE, V6, R6, STATE, STAMP);
    else if (tcp) SCAN(MIB_TCP6TABLE_OWNER_PID, V6, R6, STATE, 0);
    else if (m) SCAN(MIB_UDP6TABLE_OWNER_MODULE, V6, 0, 0, STAMP);
    else SCAN(MIB_UDP6TABLE_OWNER_PID, V6, 0, 0, 0);
    printf("snapshot %s af=%d tcp=%d module=%d match=%u own=%u\n", phase, af, tcp, m, hit.rows, hit.own);
    free(b.data);
    return hit;
}

static int exact(Match m) { return m.rows == 1 && m.own == 1; }

static int compare(const void *a, const void *b) {
    double x = *(const double *)a, y = *(const double *)b;
    return (x > y) - (x < y);
}

static void bench(int af, int tcp, int m) {
    enum { N = 500 };
    Buffer b = {0}; double samples[N]; LARGE_INTEGER hz, start, end;
    if (!QueryPerformanceFrequency(&hz)) die("counter", GetLastError());
    for (int i = -20; i < N; ++i) {
        QueryPerformanceCounter(&start);
        DWORD rc = table(&b, af, tcp, m);
        QueryPerformanceCounter(&end);
        if (rc) { printf("could-not-judge timing af=%d tcp=%d module=%d error=%lu\n", af, tcp, m, rc); free(b.data); return; }
        if (i >= 0) samples[i] = (double)(end.QuadPart - start.QuadPart) * 1e6 / (double)hz.QuadPart;
    }
    qsort(samples, N, sizeof samples[0], compare);
    printf("timing-us af=%d tcp=%d module=%d rows=%lu n=%d p50=%.2f p95=%.2f max=%.2f\n",
           af, tcp, m, *(DWORD *)b.data, N, samples[N/2-1], samples[N*95/100-1], samples[N-1]);
    free(b.data);
}

static TOKEN_USER *token_user(HANDLE token) {
    DWORD size = 0;
    GetTokenInformation(token, TokenUser, NULL, 0, &size);
    TOKEN_USER *user = size ? malloc(size) : NULL;
    if (user && GetTokenInformation(token, TokenUser, user, size, &size)) return user;
    free(user);
    return NULL;
}

static int process(DWORD pid, PSID self) {
    int verified = 0;
    HANDLE h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid);
    if (!h) printf("process pid=%lu open-error=%lu\n", pid, GetLastError());
    else {
        FILETIME start, end, kernel, user;
        WCHAR image[32768]; DWORD len = ARRAYSIZE(image); HANDLE token;
        if (GetProcessTimes(h, &start, &end, &kernel, &user)) {
            printf("process pid=%lu start=%llu\n", pid, ((unsigned long long)start.dwHighDateTime << 32) | start.dwLowDateTime);
            verified |= 1;
        } else printf("process pid=%lu times-error=%lu\n", pid, GetLastError());
        if (QueryFullProcessImageNameW(h, 0, image, &len)) printf("process pid=%lu image=%ls\n", pid, image);
        else printf("process pid=%lu image-error=%lu\n", pid, GetLastError());
        if (OpenProcessToken(h, TOKEN_QUERY, &token)) {
            TOKEN_USER *owner = token_user(token);
            if (owner) {
                int same = EqualSid(self, owner->User.Sid);
                printf("process pid=%lu token=%s\n", pid, same ? "same-sid" : "different-sid");
                verified |= same ? 2 : 4;
            } else printf("process pid=%lu token-user-unreadable\n", pid);
            free(owner); CloseHandle(token);
        } else printf("process pid=%lu token-error=%lu\n", pid, GetLastError());
        CloseHandle(h);
    }
    HANDLE snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
    PROCESSENTRY32W e = {.dwSize = sizeof e};
    if (snap == INVALID_HANDLE_VALUE) printf("toolhelp pid=%lu error=%lu\n", pid, GetLastError());
    else {
        BOOL row = Process32FirstW(snap, &e);
        while (row && e.th32ProcessID != pid) row = Process32NextW(snap, &e);
        if (row) printf("toolhelp pid=%lu parent=%lu image=%ls\n", pid, e.th32ParentProcessID, e.szExeFile);
        else printf("toolhelp pid=%lu missing error=%lu\n", pid, GetLastError());
        CloseHandle(snap);
    }
    return verified;
}

static void listening(SOCKET s) { if (listen(s, 1)) die("listen", (DWORD)WSAGetLastError()); }

static int own(int af, DWORD pid) {
    Bound udp = bound(af, SOCK_DGRAM, 0), other = bound(af, SOCK_DGRAM, 0);
    Bound server = bound(af, SOCK_STREAM, 0), peer = bound(af, SOCK_STREAM, 0);
    DWORD u = port(udp), p = port(server), r = port(peer);
    int ok = exact(snapshot(af, 0, 0, u, 0, pid, "live-canary"));
    Match a = snapshot(af, 0, 1, u, 0, pid, "first"), b = snapshot(af, 0, 1, u, 0, pid, "again");
    Match c = snapshot(af, 0, 1, port(other), 0, pid, "second-udp");
    if (exact(a) && exact(b) && exact(c))
        printf("timestamp af=%d nonzero=%d stable=%d distinct-live=%d\n", af, a.stamp != 0, a.stamp == b.stamp, a.stamp != c.stamp);
    else printf("could-not-judge udp-timestamp af=%d\n", af);
    for (int m = 0; m <= 1; ++m) snapshot(af, 1, m, p, 0, pid, "bound-not-listening");
    listening(server.s);
    ok &= exact(snapshot(af, 1, 0, p, 0, pid, "listening"));
    snapshot(af, 1, 1, p, 0, pid, "listening");
    if (connect(peer.s, &server.addr.sa, server.len)) die("loopback connect", (DWORD)WSAGetLastError());
    for (int m = 0; m <= 1; ++m) snapshot(af, 1, m, p, r, pid, "before-accept");
    SOCKET accepted = accept(server.s, NULL, NULL);
    if (accepted == INVALID_SOCKET) die("accept", (DWORD)WSAGetLastError());
    ok &= exact(snapshot(af, 1, 0, p, r, pid, "after-accept"));
    snapshot(af, 1, 1, p, r, pid, "after-accept");
    for (int m = 0; m <= 1; ++m) { bench(af, 1, m); bench(af, 0, m); }
    closesocket(accepted); closesocket(server.s); closesocket(peer.s); closesocket(udp.s); closesocket(other.s);
    printf("%s socket-controls af=%d\n", ok ? "passed" : "failed", af);
    return ok;
}

static unsigned delivery(int af, Bound first, SOCKET second) {
    SOCKET sender = sock(af, SOCK_DGRAM, 0);
    if (sendto(sender, "p", 1, 0, &first.addr.sa, first.len) != 1) die("send datagram", (DWORD)WSAGetLastError());
    fd_set set; FD_ZERO(&set); FD_SET(first.s, &set); FD_SET(second, &set);
    TIMEVAL limit = {0, 250000};
    if (select(0, &set, NULL, NULL, &limit) == SOCKET_ERROR) die("select", (DWORD)WSAGetLastError());
    char b[2]; unsigned got = 0;
    if (FD_ISSET(first.s, &set) && recv(first.s, b, sizeof b, 0) == 1 && b[0] == 'p') got |= 1;
    if (FD_ISSET(second, &set) && recv(second, b, sizeof b, 0) == 1 && b[0] == 'p') got |= 2;
    closesocket(sender);
    return got;
}

static void matrix(int af, int kind) {
    const int option[] = {0, SO_REUSEADDR, SO_EXCLUSIVEADDRUSE};
    const char *name[] = {"plain", "reuse", "exclusive"};
    for (int i = 0; i < 3; ++i) for (int j = 0; j < 3; ++j) {
        Bound first = bound(af, kind, option[i]); SOCKET second = sock(af, kind, option[j]);
        if (kind == SOCK_STREAM) listening(first.s);
        int error = bind(second, &first.addr.sa, first.len) ? WSAGetLastError() : 0, listen_error = -1;
        unsigned got[4] = {0};
        if (!error && kind == SOCK_STREAM) listen_error = listen(second, 1) ? WSAGetLastError() : 0;
        printf("bind af=%d kind=%s first=%s second=%s bind-error=%d listen-error=%d\n",
               af, kind == SOCK_STREAM ? "tcp" : "udp", name[i], name[j], error, listen_error);
        if (!error && kind == SOCK_DGRAM) {
            snapshot(af, 0, 0, port(first), 0, GetCurrentProcessId(), "competing-bind");
            for (int n = 0; n < 16; ++n) ++got[delivery(af, first, second)];
            printf("delivery af=%d first=%s second=%s none=%u first-only=%u second-only=%u both=%u\n",
                   af, name[i], name[j], got[0], got[1], got[2], got[3]);
        }
        closesocket(second); closesocket(first.s);
    }
}

static DWORD number(const char *arg, unsigned long max) {
    char *end; unsigned long n = strtoul(arg, &end, 10);
    if (*arg < '0' || *arg > '9' || *end || !n || n > max) die("invalid fixture argument", ERROR_INVALID_PARAMETER);
    return n;
}

int main(int argc, char **argv) {
    WSADATA wsa; int rc = WSAStartup(MAKEWORD(2, 2), &wsa);
    if (rc) die("WSAStartup", (DWORD)rc);
    DWORD pid = GetCurrentProcessId(), size;
    HANDLE token; TOKEN_ELEVATION elevation;
    if (!OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &token) ||
        !GetTokenInformation(token, TokenElevation, &elevation, sizeof elevation, &size)) die("own elevation", GetLastError());
    TOKEN_USER *self = token_user(token); CloseHandle(token);
    if (!self) die("own SID", ERROR_NO_TOKEN);
    printf("probe pid=%lu pointer-bits=%zu elevated=%lu\n", pid, 8 * sizeof(void *), elevation.TokenIsElevated);
    fflush(stdout);
    if (elevation.TokenIsElevated) die("run in a standard user shell", ERROR_ELEVATION_REQUIRED);
    int ok = 1;
    if (argc == 2 && !strcmp(argv[1], "hold")) {
        Bound held[4];
        for (int i = 0; i < 2; ++i) {
            int af = i ? AF_INET6 : AF_INET;
            Bound tcp = held[2*i] = bound(af, SOCK_STREAM, 0), udp = held[2*i+1] = bound(af, SOCK_DGRAM, 0);
            listening(tcp.s);
            printf("fixture: inspect %d %lu %lu %lu\n", i ? 6 : 4, pid, port(tcp), port(udp));
        }
        fflush(stdout); Sleep(180000);
        for (int i = 0; i < 4; ++i) closesocket(held[i].s);
    } else if (argc == 6 && !strcmp(argv[1], "inspect")) {
        DWORD family = number(argv[2], 6), target = number(argv[3], MAXDWORD);
        DWORD tcp = strcmp(argv[4], "-") ? number(argv[4], 65535) : 0;
        DWORD udp = strcmp(argv[5], "-") ? number(argv[5], 65535) : 0;
        if (!tcp && !udp) die("specify at least one fixture port", ERROR_INVALID_PARAMETER);
        if (family != 4 && family != 6) die("fixture family is 4 or 6", ERROR_INVALID_PARAMETER);
        int af = family == 4 ? AF_INET : AF_INET6;
        for (int m = 0; m <= 1; ++m) {
            if (tcp && !exact(snapshot(af, 1, m, tcp, 0, target, "fixture")) && !m) ok = 0;
            if (udp && !exact(snapshot(af, 0, m, udp, 0, target, "fixture")) && !m) ok = 0;
        }
        process(target, self->User.Sid);
        printf("%s fixture-pid-visibility\n", ok ? "passed" : "failed");
    } else if (argc == 2 && !strcmp(argv[1], "--missing-canary")) {
        Bound u = bound(AF_INET, SOCK_DGRAM, 0);
        if (!exact(snapshot(AF_INET, 0, 0, port(u), 0, pid, "live-control"))) die("live control not observed", ERROR_NOT_FOUND);
        closesocket(u.s); Sleep(100);
        if (exact(snapshot(AF_INET, 0, 0, port(u), 0, pid, "closed-canary"))) die("closed canary still visible", ERROR_INVALID_DATA);
        puts("failed udp-canary: intentionally removed"); ok = 0;
    } else if (argc == 1) {
        ok = process(pid, self->User.Sid) == 3;
        if (!ok) puts("failed own process start and SID control");
        for (int i = 0; i < 2; ++i) {
            int af = i ? AF_INET6 : AF_INET;
            ok &= own(af, pid); matrix(af, SOCK_STREAM); matrix(af, SOCK_DGRAM);
        }
    } else die("usage: probe [hold | inspect 4-or-6 PID TCP-PORT-or-- UDP-PORT-or-- | --missing-canary]", ERROR_INVALID_PARAMETER);
    free(self); WSACleanup();
    return ok ? 0 : 1;
}
