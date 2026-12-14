// Freestanding static ARMv7 (32-bit EABI) UHID-over-UDP daemon for NVIDIA Shield TV.
// Registers a virtual kernel HID Composite Mouse (16-bit rel X/Y + wheel + 3 buttons),
// Keyboard (D-pad / Enter / Esc), and Consumer Control (AC Back / AC Home / Media)
// via /dev/uhid (requires uid=2000 shell + group uhid, no root needed).
//
// Usage:
//   shield-uhid      (foreground)
//   shield-uhid -d   (daemonize after UDP bind + UHID registration succeed)

#include <stdint.h>
#include <stddef.h>

#define UDP_PORT            27183
#define WATCHDOG_TIMEOUT_MS 600

// ---- Linux ARM EABI syscall numbers ----
#define SYS_fork        2
#define SYS_read        3
#define SYS_write       4
#define SYS_open        5
#define SYS_close       6
#define SYS_dup2        63
#define SYS_setsid      66
#define SYS_poll        168
#define SYS_exit_group  248
#define SYS_socket      281
#define SYS_bind        282
#define SYS_sendto      290
#define SYS_recvfrom    292
#define SYS_setsockopt  294

#define O_RDWR          2
#define O_NONBLOCK      04000
#define AF_INET         2
#define SOCK_DGRAM      2
#define SOCK_NONBLOCK   04000
#define MSG_DONTWAIT    0x40
#define SOL_SOCKET      1
#define SO_REUSEADDR    2
#define SO_RCVBUF       8
#define POLLIN          0x0001
#define POLLERR         0x0008
#define POLLHUP         0x0010
#define POLLNVAL        0x0020
#define EINTR           4
#define EAGAIN          11

// ---- Linux UHID UAPI (32-on-64 compat safe: UHID_CREATE2 / UHID_INPUT2) ----
#define UHID_DESTROY            1
#define UHID_START              2
#define UHID_STOP               3
#define UHID_OPEN               4
#define UHID_CLOSE              5
#define UHID_OUTPUT             6
#define UHID_GET_REPORT         9
#define UHID_GET_REPORT_REPLY   10
#define UHID_CREATE2            11
#define UHID_INPUT2             12
#define UHID_SET_REPORT         13
#define UHID_SET_REPORT_REPLY   14

#define BUS_VIRTUAL             0x06

struct uhid_create2_req {
    uint8_t  name[128];
    uint8_t  phys[64];
    uint8_t  uniq[64];
    uint16_t rd_size;
    uint16_t bus;
    uint32_t vendor;
    uint32_t product;
    uint32_t version;
    uint32_t country;
    uint8_t  rd_data[4096];
} __attribute__((__packed__));

struct uhid_input2_req {
    uint16_t size;
    uint8_t  data[4096];
} __attribute__((__packed__));

struct uhid_get_report_req {
    uint32_t id;
    uint8_t  rnum;
    uint8_t  rtype;
} __attribute__((__packed__));

struct uhid_get_report_reply_req {
    uint32_t id;
    uint16_t err;
    uint16_t size;
    uint8_t  data[4096];
} __attribute__((__packed__));

struct uhid_set_report_req {
    uint32_t id;
    uint8_t  rnum;
    uint8_t  rtype;
    uint16_t size;
    uint8_t  data[4096];
} __attribute__((__packed__));

struct uhid_set_report_reply_req {
    uint32_t id;
    uint16_t err;
} __attribute__((__packed__));

struct uhid_event {
    uint32_t type;
    union {
        struct uhid_create2_req          create2;
        struct uhid_input2_req           input2;
        struct uhid_get_report_req       get_report;
        struct uhid_get_report_reply_req get_report_reply;
        struct uhid_set_report_req       set_report;
        struct uhid_set_report_reply_req set_report_reply;
        uint8_t                          raw[4376];
    } u;
} __attribute__((__packed__));

_Static_assert(sizeof(struct uhid_create2_req) == 4372, "uhid_create2_req size mismatch");
_Static_assert(sizeof(struct uhid_event) == 4380, "uhid_event size mismatch");

struct sockaddr_in {
    uint16_t sin_family;
    uint16_t sin_port;
    uint32_t sin_addr;
    uint8_t  sin_zero[8];
};

struct pollfd {
    int32_t fd;
    int16_t events;
    int16_t revents;
};

// ---- Raw ARM EABI syscalls ----
static inline long sc0(long n) {
    register long r0 __asm__("r0");
    register long r7 __asm__("r7") = n;
    __asm__ volatile("svc #0" : "=r"(r0) : "r"(r7) : "memory");
    return r0;
}

static inline long sc1(long n, long a0) {
    register long r0 __asm__("r0") = a0;
    register long r7 __asm__("r7") = n;
    __asm__ volatile("svc #0" : "+r"(r0) : "r"(r7) : "memory");
    return r0;
}

static inline long sc2(long n, long a0, long a1) {
    register long r0 __asm__("r0") = a0;
    register long r1 __asm__("r1") = a1;
    register long r7 __asm__("r7") = n;
    __asm__ volatile("svc #0" : "+r"(r0) : "r"(r1), "r"(r7) : "memory");
    return r0;
}

static inline long sc3(long n, long a0, long a1, long a2) {
    register long r0 __asm__("r0") = a0;
    register long r1 __asm__("r1") = a1;
    register long r2 __asm__("r2") = a2;
    register long r7 __asm__("r7") = n;
    __asm__ volatile("svc #0" : "+r"(r0) : "r"(r1), "r"(r2), "r"(r7) : "memory");
    return r0;
}

static inline long sc5(long n, long a0, long a1, long a2, long a3, long a4) {
    register long r0 __asm__("r0") = a0;
    register long r1 __asm__("r1") = a1;
    register long r2 __asm__("r2") = a2;
    register long r3 __asm__("r3") = a3;
    register long r4 __asm__("r4") = a4;
    register long r7 __asm__("r7") = n;
    __asm__ volatile("svc #0" : "+r"(r0) : "r"(r1), "r"(r2), "r"(r3), "r"(r4), "r"(r7) : "memory");
    return r0;
}

static inline long sc6(long n, long a0, long a1, long a2, long a3, long a4, long a5) {
    register long r0 __asm__("r0") = a0;
    register long r1 __asm__("r1") = a1;
    register long r2 __asm__("r2") = a2;
    register long r3 __asm__("r3") = a3;
    register long r4 __asm__("r4") = a4;
    register long r5 __asm__("r5") = a5;
    register long r7 __asm__("r7") = n;
    __asm__ volatile("svc #0" : "+r"(r0) : "r"(r1), "r"(r2), "r"(r3), "r"(r4), "r"(r5), "r"(r7) : "memory");
    return r0;
}

// ---- Minimal memory/string helpers ----
void *memset(void *dst, int c, size_t n) {
    uint8_t *p = (uint8_t *)dst;
    while (n--) *p++ = (uint8_t)c;
    return dst;
}

void *memcpy(void *dst, const void *src, size_t n) {
    uint8_t *d = (uint8_t *)dst;
    const uint8_t *s = (const uint8_t *)src;
    while (n--) *d++ = *s++;
    return dst;
}

static void log_str(const char *s) {
    size_t len = 0;
    while (s[len]) len++;
    sc3(SYS_write, 2, (long)s, (long)len);
}

static void log_int(long v) {
    char buf[24];
    int i = 0;
    if (v < 0) {
        log_str("-");
        v = -v;
    }
    if (v == 0) {
        log_str("0");
        return;
    }
    while (v > 0 && i < 23) {
        buf[i++] = (char)('0' + (v % 10));
        v /= 10;
    }
    while (i > 0) {
        char c = buf[--i];
        sc3(SYS_write, 2, (long)&c, 1);
    }
}

static uint16_t htons_u16(uint16_t v) {
    return (uint16_t)((v >> 8) | (v << 8));
}

// ---- Composite HID Report Descriptor ----
// Report ID 1: Relative Mouse (3 buttons, 16-bit X, 16-bit Y, 8-bit Wheel) -> 7 bytes total
// Report ID 2: Keyboard (modifiers + reserved + 6 keycodes)               -> 9 bytes total
// Report ID 3: Consumer Control (16-bit usage: AC Back/Home/Media)        -> 3 bytes total
static const uint8_t HID_RDESC[] = {
    // Report ID 1: Relative Mouse
    0x05, 0x01,        // Usage Page (Generic Desktop)
    0x09, 0x02,        // Usage (Mouse)
    0xA1, 0x01,        // Collection (Application)
    0x85, 0x01,        //   Report ID (1)
    0x09, 0x01,        //   Usage (Pointer)
    0xA1, 0x00,        //   Collection (Physical)
    0x05, 0x09,        //     Usage Page (Button)
    0x19, 0x01,        //     Usage Minimum (1)
    0x29, 0x03,        //     Usage Maximum (3)
    0x15, 0x00,        //     Logical Minimum (0)
    0x25, 0x01,        //     Logical Maximum (1)
    0x95, 0x03,        //     Report Count (3)
    0x75, 0x01,        //     Report Size (1)
    0x81, 0x02,        //     Input (Data, Var, Abs)
    0x95, 0x01,        //     Report Count (1)
    0x75, 0x05,        //     Report Size (5)
    0x81, 0x03,        //     Input (Const, Var, Abs)
    0x05, 0x01,        //     Usage Page (Generic Desktop)
    0x09, 0x30,        //     Usage (X)
    0x09, 0x31,        //     Usage (Y)
    0x16, 0x01, 0x80,  //     Logical Minimum (-32767)
    0x26, 0xFF, 0x7F,  //     Logical Maximum (32767)
    0x75, 0x10,        //     Report Size (16)
    0x95, 0x02,        //     Report Count (2)
    0x81, 0x06,        //     Input (Data, Var, Rel)
    0x09, 0x38,        //     Usage (Wheel)
    0x15, 0x81,        //     Logical Minimum (-127)
    0x25, 0x7F,        //     Logical Maximum (127)
    0x75, 0x08,        //     Report Size (8)
    0x95, 0x01,        //     Report Count (1)
    0x81, 0x06,        //     Input (Data, Var, Rel)
    0xC0,              //   End Collection
    0xC0,              // End Collection

    // Report ID 2: Keyboard
    0x05, 0x01,        // Usage Page (Generic Desktop)
    0x09, 0x06,        // Usage (Keyboard)
    0xA1, 0x01,        // Collection (Application)
    0x85, 0x02,        //   Report ID (2)
    0x05, 0x07,        //   Usage Page (Keyboard/Keypad)
    0x19, 0xE0,        //   Usage Minimum (Left Control)
    0x29, 0xE7,        //   Usage Maximum (Right GUI)
    0x15, 0x00,        //   Logical Minimum (0)
    0x25, 0x01,        //   Logical Maximum (1)
    0x75, 0x01,        //   Report Size (1)
    0x95, 0x08,        //   Report Count (8)
    0x81, 0x02,        //   Input (Data, Var, Abs)
    0x95, 0x01,        //   Report Count (1)
    0x75, 0x08,        //   Report Size (8)
    0x81, 0x01,        //   Input (Const, Array, Abs)
    0x95, 0x06,        //   Report Count (6)
    0x75, 0x08,        //   Report Size (8)
    0x15, 0x00,        //   Logical Minimum (0)
    0x26, 0xFF, 0x00,  //   Logical Maximum (255)
    0x05, 0x07,        //   Usage Page (Keyboard/Keypad)
    0x19, 0x00,        //   Usage Minimum (0)
    0x2A, 0xFF, 0x00,  //   Usage Maximum (255)
    0x81, 0x00,        //   Input (Data, Array, Abs)
    0xC0,              // End Collection

    // Report ID 3: Consumer Control
    0x05, 0x0C,        // Usage Page (Consumer)
    0x09, 0x01,        // Usage (Consumer Control)
    0xA1, 0x01,        // Collection (Application)
    0x85, 0x03,        //   Report ID (3)
    0x15, 0x00,        //   Logical Minimum (0)
    0x26, 0xFF, 0x03,  //   Logical Maximum (0x03FF)
    0x19, 0x00,        //   Usage Minimum (0)
    0x2A, 0xFF, 0x03,  //   Usage Maximum (0x03FF)
    0x75, 0x10,        //   Report Size (16)
    0x95, 0x01,        //   Report Count (1)
    0x81, 0x00,        //   Input (Data, Array, Abs)
    0xC0,              // End Collection
};

static struct uhid_event g_tx_ev;
static struct uhid_event g_rx_ev;

static long uhid_send_report(int uhid_fd, const uint8_t *report, uint16_t size) {
    g_tx_ev.type = UHID_INPUT2;
    g_tx_ev.u.input2.size = size;
    memcpy(g_tx_ev.u.input2.data, report, size);
    return sc3(SYS_write, uhid_fd, (long)&g_tx_ev, (long)sizeof(g_tx_ev));
}

static void handle_uhid_read(int uhid_fd) {
    for (;;) {
        long n = sc3(SYS_read, uhid_fd, (long)&g_rx_ev, (long)sizeof(g_rx_ev));
        if (n < 4) return;
        if (g_rx_ev.type == UHID_GET_REPORT) {
            memset(&g_tx_ev, 0, sizeof(g_tx_ev));
            g_tx_ev.type = UHID_GET_REPORT_REPLY;
            g_tx_ev.u.get_report_reply.id = g_rx_ev.u.get_report.id;
            g_tx_ev.u.get_report_reply.err = 5; // EIO
            sc3(SYS_write, uhid_fd, (long)&g_tx_ev, (long)sizeof(g_tx_ev));
        } else if (g_rx_ev.type == UHID_SET_REPORT) {
            memset(&g_tx_ev, 0, sizeof(g_tx_ev));
            g_tx_ev.type = UHID_SET_REPORT_REPLY;
            g_tx_ev.u.set_report_reply.id = g_rx_ev.u.set_report.id;
            g_tx_ev.u.set_report_reply.err = 0;
            sc3(SYS_write, uhid_fd, (long)&g_tx_ev, (long)sizeof(g_tx_ev));
        }
    }
}

static void daemonize(void) {
    long pid = sc0(SYS_fork);
    if (pid > 0) sc1(SYS_exit_group, 0);
    if (pid < 0) return;
    sc0(SYS_setsid);
    pid = sc0(SYS_fork);
    if (pid > 0) sc1(SYS_exit_group, 0);
    long devnull = sc3(SYS_open, (long)"/dev/null", O_RDWR, 0);
    if (devnull >= 0) {
        sc2(SYS_dup2, devnull, 0);
        sc2(SYS_dup2, devnull, 1);
        sc2(SYS_dup2, devnull, 2);
        if (devnull > 2) sc1(SYS_close, devnull);
    }
}

static int seq_is_newer(int have_seq, uint8_t last_seq, uint8_t seq) {
    if (!have_seq) return 1;
    int8_t diff = (int8_t)(seq - last_seq);
    // Drop only recent out-of-order / duplicate packets (0..15 behind).
    // Larger jumps indicate a TV bridge restart or long idle wrap -> accept & re-anchor.
    if (diff <= 0 && diff >= -15) return 0;
    return 1;
}

void c_main(int argc, char **argv) {
    int want_daemon = 0;
    if (argc > 1 && argv[1][0] == '-' && argv[1][1] == 'd' && argv[1][2] == '\0') {
        want_daemon = 1;
    }

    // Bind non-blocking UDP socket first so a duplicate launch fails fast without UHID churn
    long sock_fd = sc3(SYS_socket, AF_INET, SOCK_DGRAM | SOCK_NONBLOCK, 0);
    if (sock_fd < 0) {
        log_str("ERR: socket() failed: ");
        log_int(sock_fd);
        log_str("\n");
        sc1(SYS_exit_group, 3);
    }

    int one = 1;
    sc5(SYS_setsockopt, sock_fd, SOL_SOCKET, SO_REUSEADDR, (long)&one, sizeof(one));
    int rcvbuf = 262144;
    sc5(SYS_setsockopt, sock_fd, SOL_SOCKET, SO_RCVBUF, (long)&rcvbuf, sizeof(rcvbuf));

    struct sockaddr_in addr;
    memset(&addr, 0, sizeof(addr));
    addr.sin_family = AF_INET;
    addr.sin_port = htons_u16(UDP_PORT);
    addr.sin_addr = 0;

    long ret = sc3(SYS_bind, sock_fd, (long)&addr, sizeof(addr));
    if (ret < 0) {
        log_str("ERR: bind() failed: ");
        log_int(ret);
        log_str("\n");
        sc1(SYS_close, sock_fd);
        sc1(SYS_exit_group, 4);
    }

    long uhid_fd = sc3(SYS_open, (long)"/dev/uhid", O_RDWR | O_NONBLOCK, 0);
    if (uhid_fd < 0) {
        log_str("ERR: open(/dev/uhid) failed: ");
        log_int(uhid_fd);
        log_str("\n");
        sc1(SYS_close, sock_fd);
        sc1(SYS_exit_group, 1);
    }

    memset(&g_tx_ev, 0, sizeof(g_tx_ev));
    g_tx_ev.type = UHID_CREATE2;
    const char name[] = "LG Magic Remote Bridge";
    const char phys[] = "udp/lg-magic-remote";
    const char uniq[] = "lg-c5-pointer";
    memcpy(g_tx_ev.u.create2.name, name, sizeof(name));
    memcpy(g_tx_ev.u.create2.phys, phys, sizeof(phys));
    memcpy(g_tx_ev.u.create2.uniq, uniq, sizeof(uniq));
    g_tx_ev.u.create2.rd_size = (uint16_t)sizeof(HID_RDESC);
    g_tx_ev.u.create2.bus = BUS_VIRTUAL;
    g_tx_ev.u.create2.vendor = 0x1209;
    g_tx_ev.u.create2.product = 0xC501;
    g_tx_ev.u.create2.version = 1;
    g_tx_ev.u.create2.country = 0;
    memcpy(g_tx_ev.u.create2.rd_data, HID_RDESC, sizeof(HID_RDESC));

    ret = sc3(SYS_write, uhid_fd, (long)&g_tx_ev, (long)sizeof(g_tx_ev));
    if (ret < 0) {
        log_str("ERR: UHID_CREATE2 failed: ");
        log_int(ret);
        log_str("\n");
        sc1(SYS_close, uhid_fd);
        sc1(SYS_close, sock_fd);
        sc1(SYS_exit_group, 2);
    }

    log_str("shield-uhid ready on udp:27183 (uhid registered)\n");

    if (want_daemon) {
        daemonize();
    }

    struct pollfd fds[2];
    fds[0].fd = (int32_t)sock_fd;
    fds[0].events = POLLIN;
    fds[1].fd = (int32_t)uhid_fd;
    fds[1].events = POLLIN;

    uint8_t pkt[64];
    uint8_t rep[16];
    struct sockaddr_in peer;
    uint32_t peer_len;

    // Track held input state for stuck-button/key watchdog & sequence ordering
    uint8_t held_buttons = 0;
    int held_keys = 0;
    uint16_t held_consumer = 0;
    int have_seq = 0;
    uint8_t last_seq = 0;

    for (;;) {
        fds[0].revents = 0;
        fds[1].revents = 0;
        int any_held = (held_buttons != 0 || held_keys != 0 || held_consumer != 0);
        long pr = sc3(SYS_poll, (long)fds, 2, any_held ? WATCHDOG_TIMEOUT_MS : -1);
        if (pr < 0) {
            if (pr == -EINTR) continue;
            break;
        }

        if (pr == 0) {
            // Watchdog fired while an input was held -> release everything cleanly
            if (held_buttons) {
                uint8_t r[7] = { 0x01, 0, 0, 0, 0, 0, 0 };
                uhid_send_report((int)uhid_fd, r, 7);
                held_buttons = 0;
            }
            if (held_keys) {
                uint8_t r[9] = { 0x02, 0, 0, 0, 0, 0, 0, 0, 0 };
                uhid_send_report((int)uhid_fd, r, 9);
                held_keys = 0;
            }
            if (held_consumer) {
                uint8_t r[3] = { 0x03, 0, 0 };
                uhid_send_report((int)uhid_fd, r, 3);
                held_consumer = 0;
            }
            have_seq = 0;
            continue;
        }

        if ((fds[0].revents | fds[1].revents) & (POLLERR | POLLHUP | POLLNVAL)) {
            break;
        }

        if (fds[1].revents & POLLIN) {
            handle_uhid_read((int)uhid_fd);
        }

        if (fds[0].revents & POLLIN) {
            for (;;) {
                peer_len = sizeof(peer);
                long n = sc6(SYS_recvfrom, sock_fd, (long)pkt, sizeof(pkt), MSG_DONTWAIT,
                             (long)&peer, (long)&peer_len);
                if (n < 0) {
                    if (n == -EAGAIN) break;
                    break;
                }
                if (n < 4 || pkt[0] != 'L' || pkt[1] != 'P') continue;

                uint8_t type = pkt[2];
                uint8_t seq = pkt[3];

                if (type == 0x00 && n == 4) {
                    // PING: echo back immediately without altering input seq tracking
                    sc6(SYS_sendto, sock_fd, (long)pkt, 4, MSG_DONTWAIT, (long)&peer, peer_len);
                    continue;
                }

                // Drop stale/out-of-order packets so late press cannot overwrite release
                if (!seq_is_newer(have_seq, last_seq, seq)) {
                    continue;
                }
                last_seq = seq;
                have_seq = 1;

                if (type == 0x01 && n == 10) {
                    // MOUSE: [L, P, 1, seq, buttons, dx_lo, dx_hi, dy_lo, dy_hi, wheel]
                    uint8_t buttons = pkt[4] & 0x07;
                    int16_t dx = (int16_t)((uint16_t)pkt[5] | ((uint16_t)pkt[6] << 8));
                    int16_t dy = (int16_t)((uint16_t)pkt[7] | ((uint16_t)pkt[8] << 8));
                    int8_t wheel = (int8_t)pkt[9];
                    if (dx == -32768) dx = -32767;
                    if (dy == -32768) dy = -32767;
                    if (wheel == -128) wheel = -127;

                    rep[0] = 0x01;
                    rep[1] = buttons;
                    rep[2] = (uint8_t)((uint16_t)dx & 0xFF);
                    rep[3] = (uint8_t)(((uint16_t)dx >> 8) & 0xFF);
                    rep[4] = (uint8_t)((uint16_t)dy & 0xFF);
                    rep[5] = (uint8_t)(((uint16_t)dy >> 8) & 0xFF);
                    rep[6] = (uint8_t)wheel;
                    uhid_send_report((int)uhid_fd, rep, 7);
                    held_buttons = buttons;
                } else if (type == 0x02 && n == 11) {
                    // KEY: [L, P, 2, seq, modifiers, k0..k5]
                    rep[0] = 0x02;
                    rep[1] = pkt[4];
                    rep[2] = 0x00;
                    int any = (pkt[4] != 0);
                    for (int i = 0; i < 6; i++) {
                        rep[3 + i] = pkt[5 + i];
                        if (pkt[5 + i] != 0) any = 1;
                    }
                    uhid_send_report((int)uhid_fd, rep, 9);
                    held_keys = any;
                } else if (type == 0x03 && n == 6) {
                    // CONSUMER: [L, P, 3, seq, usage_lo, usage_hi]
                    uint16_t usage = (uint16_t)pkt[4] | ((uint16_t)pkt[5] << 8);
                    if (usage > 0x03FF) usage = 0;
                    rep[0] = 0x03;
                    rep[1] = (uint8_t)(usage & 0xFF);
                    rep[2] = (uint8_t)((usage >> 8) & 0xFF);
                    uhid_send_report((int)uhid_fd, rep, 3);
                    held_consumer = usage;
                }
            }
        }
    }

    memset(&g_tx_ev, 0, sizeof(g_tx_ev));
    g_tx_ev.type = UHID_DESTROY;
    sc3(SYS_write, uhid_fd, (long)&g_tx_ev, (long)sizeof(g_tx_ev));
    sc1(SYS_close, sock_fd);
    sc1(SYS_close, uhid_fd);
    sc1(SYS_exit_group, 0);
}

__attribute__((naked)) void _start(void) {
    __asm__ volatile(
        "ldr r0, [sp]\n"       // argc
        "add r1, sp, #4\n"     // argv
        "bic sp, sp, #7\n"     // 8-byte stack alignment for ARM EABI
        "bl c_main\n"
        "mov r0, #0\n"
        "mov r7, #248\n"
        "svc #0\n"
    );
}
