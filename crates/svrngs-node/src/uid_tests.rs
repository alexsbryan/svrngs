#![allow(clippy::disallowed_methods, reason = "a test dials what it runs")]
use super::*;

#[allow(
    clippy::duplicate_mod,
    reason = "the one TIMING home; the other unit tests load it too"
)]
#[path = "../tests/common/timing.rs"]
mod timing;

fn at(addr: &str) -> SocketAddr {
    addr.parse().unwrap()
}

/// A `MIB_{TCP,UDP}{,6}TABLE_OWNER_PID` as IP Helper writes it: its count,
/// then each row's DWORDs little-endian, its addresses and ports in network
/// order, as the probe read them on Windows Server 2025
/// (`demo/runs/windows-socket-probe/2026-11-30-runner/`).
fn table(tcp: bool, rows: &[(SocketAddr, Option<SocketAddr>, u32, u32)]) -> Vec<u8> {
    let mut t = (rows.len() as u32).to_le_bytes().to_vec();
    let port = |a: SocketAddr| [&a.port().to_be_bytes()[..], &[0, 0]].concat();
    for &(local, peer, state, pid) in rows {
        match (local.ip(), tcp) {
            (IpAddr::V4(ip), true) => {
                let IpAddr::V4(to) = peer.unwrap().ip() else {
                    unreachable!()
                };
                t.extend(state.to_le_bytes());
                t.extend(
                    [
                        &ip.octets()[..],
                        &port(local),
                        &to.octets(),
                        &port(peer.unwrap()),
                    ]
                    .concat(),
                );
            }
            (IpAddr::V6(ip), true) => {
                let IpAddr::V6(to) = peer.unwrap().ip() else {
                    unreachable!()
                };
                t.extend(
                    [
                        &ip.octets()[..],
                        &[0; 4],
                        &port(local),
                        &to.octets(),
                        &[0; 4],
                        &port(peer.unwrap()),
                    ]
                    .concat(),
                );
                t.extend(state.to_le_bytes());
            }
            (IpAddr::V4(ip), false) => t.extend([&ip.octets()[..], &port(local)].concat()),
            (IpAddr::V6(ip), false) => t.extend([&ip.octets()[..], &[0; 4], &port(local)].concat()),
        }
        t.extend(pid.to_le_bytes());
    }
    t
}

/// This process's start, read as a share's process is, is whole as a JSON
/// number, below 2^53: the home page carries it back as one, and a start it
/// rounded named another process, so the share was refused as stopped.
/// Red on Windows with its FILETIME as read, 100 ns since 1601, ~1.3e17
/// (run 46579519201: "svrngs can't share port 8096: that program stopped").
#[test]
fn a_process_s_start_is_whole_as_a_page_s_number() {
    let start = start(std::process::id()).expect("this process's start is read");
    assert!(
        start < 1 << 53,
        "{start} is past 2^53, which a page's number rounds"
    );
}

#[test]
fn ip_helper_s_tables_are_read_where_they_hold_it() {
    let (listening, end) = (at("127.0.0.1:8096"), Some(at("0.0.0.0:0")));
    let (server, door) = (at("127.0.0.1:8096"), at("127.0.0.1:51001"));
    let four = table(
        true,
        &[
            (listening, end, win::LISTEN, 4100),
            (server, Some(door), 5, 4100),
        ],
    );
    let rows = win::rows(&four, true, false).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(
        (rows[0].local, rows[0].state, rows[0].pid),
        (listening, win::LISTEN, 4100)
    );
    assert_eq!((rows[1].peer, rows[1].state), (Some(door), 5));
    let six = table(true, &[(at("[::1]:8096"), Some(at("[::1]:51002")), 5, 77)]);
    let rows = win::rows(&six, true, true).unwrap();
    assert_eq!(
        (rows[0].local, rows[0].peer, rows[0].pid),
        (at("[::1]:8096"), Some(at("[::1]:51002")), 77)
    );
    let udp = table(
        false,
        &[
            (at("127.0.0.1:34197"), None, 0, 9),
            (at("0.0.0.0:34197"), None, 0, 10),
        ],
    );
    let rows = win::rows(&udp, false, false).unwrap();
    assert_eq!(
        (rows[1].local, rows[1].peer, rows[1].pid),
        (at("0.0.0.0:34197"), None, 10)
    );
    let udp6 = table(false, &[(at("[::]:34197"), None, 0, 11)]);
    assert_eq!(
        win::rows(&udp6, false, true).unwrap()[0].local,
        at("[::]:34197")
    );
    // A table shorter than its count is refused, never read in part.
    assert!(win::rows(&four[..four.len() - 1], true, false).is_err());
    assert!(win::rows(&[1, 0], false, false).is_err());
    assert_eq!(win::rows(&0u32.to_le_bytes(), false, true), Ok(vec![]));
}

#[test]
fn a_sid_s_rid_and_toolhelp_s_parents_are_read_where_they_hold_them() {
    // S-1-5-21-1-2-3-1001: revision 1, five sub-authorities.
    let mut sid = vec![1, 5, 0, 0, 0, 0, 0, 5];
    for a in [21u32, 1, 2, 3, 1001] {
        sid.extend(a.to_le_bytes());
    }
    assert_eq!(win::rid(&sid), Some(1001));
    assert_eq!(win::rid(&sid[..sid.len() - 1]), None, "short");
    assert_eq!(
        win::rid(&[1, 0, 0, 0, 0, 0, 0, 5]),
        None,
        "no sub-authority"
    );
    let pairs: Vec<u8> = [(4100u32, 900u32), (900, 4)]
        .iter()
        .flat_map(|(p, q)| [p.to_le_bytes(), q.to_le_bytes()].concat())
        .collect();
    assert_eq!(
        win::parents(&pairs),
        BTreeMap::from([(4100, 900), (900, 4)])
    );
}

/// One `inet_diag_msg` as sock_diag answers it, `family` 2 or 10, its
/// local and remote ports and addresses, cookie, uid and inode, then a
/// `INET_DIAG_CGROUP_ID` attribute when `cgroup` is given, behind an
/// attribute svrngs passes over, as the kernel's padding is.
fn message(
    family: u8,
    (local, peer): (SocketAddr, SocketAddr),
    (cookie, uid, inode): (u64, u32, u32),
    cgroup: Option<u64>,
) -> Vec<u8> {
    let ip = |a: SocketAddr| match a.ip() {
        IpAddr::V4(v4) => [&v4.octets()[..], &[0; 12]].concat(),
        IpAddr::V6(v6) => v6.octets().to_vec(),
    };
    let mut m = vec![family, 10, 0, 0];
    m.extend(local.port().to_be_bytes());
    m.extend(peer.port().to_be_bytes());
    m.extend(ip(local));
    m.extend(ip(peer));
    m.extend([0; 4]);
    m.extend((cookie as u32).to_ne_bytes());
    m.extend(((cookie >> 32) as u32).to_ne_bytes());
    m.extend([0; 12]);
    m.extend(uid.to_ne_bytes());
    m.extend(inode.to_ne_bytes());
    m.extend([8, 0, 15, 0, 0, 0, 0, 0]);
    if let Some(cgroup) = cgroup {
        m.extend([12, 0, 21, 0]);
        m.extend(cgroup.to_ne_bytes());
    }
    m
}

/// `body` as one netlink message of `kind`, padded to 4 bytes.
fn netlink(kind: u16, body: &[u8]) -> Vec<u8> {
    let mut m = u32::try_from(16 + body.len())
        .unwrap()
        .to_ne_bytes()
        .to_vec();
    m.extend(kind.to_ne_bytes());
    m.extend([0; 10]);
    m.extend(body);
    m.resize((m.len() + 3) & !3, 0);
    m
}

/// **sock_diag's answer is read where it holds it** (SHARE_BINDING §5.1):
/// the dump asked is 84 bytes, its filter the local port, going past its
/// end when the port differs; a listener's cookie (both its words), uid,
/// inode and cgroup are read, an IPv6 one's address and `IPV6_V6ONLY` too;
/// a socket with no cgroup attribute reads none; `NLMSG_DONE` ends the
/// dump, and an error, or a message cut short, refuses it. Planted, each
/// watched failing: the cookie's high word dropped (`0x100e` for
/// `0x1_0000_100e`); the attributes read from 68, the inode's offset (no
/// cgroup read); `INET_DIAG_SKV6ONLY` not read (the IPv6-only one dual).
#[test]
fn sock_diag_s_answer_is_read_where_it_holds_it() {
    let asked = diag::request(10, Raw::Udp, u32::MAX, 34197);
    assert_eq!(asked.len(), 84);
    assert_eq!((asked[16], asked[17]), (10, 17), "IPv6, UDP");
    let filter = [12, 0, 1, 0, 11, 8, 12, 0, 0, 0, 0x95, 0x85];
    assert_eq!(
        &asked[72..],
        &filter[..],
        "S_EQ 34197, on 8 or past the end"
    );
    let listener = (at("0.0.0.0:8000"), at("0.0.0.0:0"));
    let v6 = (at("[::]:8000"), at("[::]:0"));
    let mut answer = netlink(
        20,
        &message(2, listener, (0x1_0000_100e, 1000, 5501), Some(4242)),
    );
    let mut only = message(10, v6, (0x700e, 193, 5502), None);
    only.extend([5, 0, 11, 0, 1, 0, 0, 0]);
    answer.extend(netlink(20, &only));
    let (mut found, done) = (Vec::new(), diag::read(&answer, &mut Vec::new()));
    assert_eq!(done, Ok(false), "no NLMSG_DONE yet");
    answer.extend(netlink(3, &0u32.to_ne_bytes()));
    assert_eq!(diag::read(&answer, &mut found), Ok(true));
    let read: Vec<_> = found
        .iter()
        .map(|d| (d.local, d.cookie, d.uid, d.inode, d.cgroup, d.v6only))
        .collect();
    assert_eq!(
        read,
        [
            (listener.0, 0x1_0000_100e, 1000, 5501, Some(4242), false),
            (v6.0, 0x700e, 193, 5502, None, true)
        ]
    );
    assert!(
        diag::read(&netlink(2, &(-22i32).to_ne_bytes()), &mut found).is_err(),
        "NLMSG_ERROR"
    );
    assert!(
        diag::read(&netlink(3, &(-22i32).to_ne_bytes()), &mut found).is_err(),
        "DONE with an error"
    );
    assert!(diag::read(&answer[..40], &mut found).is_err(), "cut short");
}

/// The `socket_fdinfo` `PROC_PIDFDSOCKETINFO` answered for a TCP socket that
/// had dialled 127.0.0.1:61125 from 127.0.0.1:61126, and for a UDP socket on
/// 127.0.0.1:63655 (2026-11-18, a C program), kernel pointers zeroed.
fn record(protocol: &str) -> Vec<u8> {
    let hex = match protocol {
        "tcp" => include_str!("fixtures/socket_fdinfo.tcp.hex"),
        _ => include_str!("fixtures/socket_fdinfo.udp.hex"),
    };
    hex::decode(hex.trim()).unwrap()
}

/// **libproc's records are read where they hold it** (LEND_OWNER §5, 2;
/// SHARE_BINDING §5.1): a captured TCP socket's local and foreign address
/// and its handle; a UDP socket's, bound and connected to none, and the same
/// with both `insi_vflag` flags on every address, read as IPv6's and dual;
/// a socket of neither, none; the `proc_bsdinfo` a process read of itself,
/// uid 502, its parent and its start in 2026, and a record of another
/// length, none; a `proc_vnodepathinfo`'s folder. Planted, each watched
/// failing: the local and foreign addresses' offsets swapped (the ends read
/// backwards); the uid read at 24, `pbi_gid` (20); the generation count
/// read at 160, `soi_so`, the handle libproc names a socket by in one read
/// (another number);
/// both flags read as IPv4 (the dual socket read as 0.0.0.0, not dual).
#[test]
fn libproc_s_records_are_read_where_they_hold_it() {
    assert_eq!(
        record("tcp").len(),
        record::SOCKET_LEN,
        "the capture's length"
    );
    let mut tcp = record("tcp");
    tcp[272..280].copy_from_slice(&0x602d_d91e_a0a6_f331u64.to_ne_bytes());
    let dialled = (at("127.0.0.1:61126"), at("127.0.0.1:61125"));
    assert_eq!(
        record::socket(&tcp),
        Some((Raw::Tcp, 0x602d_d91e_a0a6_f331, dialled, false))
    );
    // Its generation count as captured.
    let udp = record::socket(&record("udp"));
    let bound = (at("127.0.0.1:63655"), at("0.0.0.0:0"));
    assert_eq!(udp, Some((Raw::Udp, 71_345_560, bound, false)));
    // The same socket on every IPv6 address, taking IPv4's too: both flags.
    let mut dual = record("udp");
    dual[288] = 3;
    dual[312..328].fill(0);
    let every = (at("[::]:63655"), at("[::]:0"));
    assert_eq!(
        record::socket(&dual),
        Some((Raw::Udp, 71_345_560, every, true))
    );
    let mut unix = record("tcp");
    unix[256..260].copy_from_slice(&0u32.to_ne_bytes());
    assert_eq!(record::socket(&unix), None);
    // Its `soi_options`: the capture's none, then `SO_REUSEPORT` with
    // `SO_ACCEPTCONN` beside it, as a listener on this Mac read (0x202).
    let mut shared = record("udp");
    assert!(!record::reuses(&shared), "the capture's options are none");
    shared[188..190].copy_from_slice(&0x202u16.to_ne_bytes());
    assert!(record::reuses(&shared), "SO_REUSEPORT read");
    // The capture's `proc_bsdinfo`, then a `proc_uniqidentifierinfo`: its
    // UUID, then its unique id.
    let mut bsd = hex::decode(include_str!("fixtures/proc_bsdinfo.hex").trim()).unwrap();
    bsd.extend([[0; 16].as_slice(), &2_853_096u64.to_ne_bytes(), &[0; 32]].concat());
    let (uid, (ppid, start, unique)) = record::bsd(&bsd).expect("the capture reads");
    assert_eq!((uid, ppid, unique), (502, 75476, 2_853_096));
    let year = 1_767_225_600..1_798_761_600;
    assert!(year.contains(&(start / 1_000_000)), "{start}");
    assert_eq!(record::bsd(&bsd[..136]), None);
    assert_eq!(record::bsd(&bsd[..128]), None);
    let mut vnode = vec![0u8; record::VNODE_LEN];
    vnode[152..166].copy_from_slice(b"/Users/a/dev/g");
    assert_eq!(record::cwd(&vnode), Some("/Users/a/dev/g".into()));
    assert_eq!(record::cwd(&vnode[..100]), None);
}

/// **This computer answers whose each end of a connection made here is**:
/// a listener and the socket that dialled it, each end ours, the uid that
/// owns the folder this test made, which [`mine`] says too. On a Mac also:
/// a connection its listener accepts after the first missed read, in no
/// process's files until then, found by the retry; one never accepted is not
/// this account's. Read as this computer reads them, so it passes on each
/// only with its reader right; and one accepted 300 ms on. Planted on the
/// Mac, watched failing: one scan, no look again (the late accept not this
/// account's); and ACCEPT_WITHIN at 100 ms (accepted 300 ms on, not
/// this account's).
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
#[test]
fn this_computer_answers_whose_each_end_of_a_connection_made_here_is() {
    #[cfg(unix)]
    let uid = {
        use std::os::unix::fs::MetadataExt as _;
        let dir = tempfile::tempdir().unwrap();
        let uid = std::fs::metadata(dir.path()).unwrap().uid();
        assert_eq!(mine(), Ok(uid));
        uid
    };
    // Windows names this account by its SID's RID, compared only with itself.
    #[cfg(windows)]
    let uid = mine().unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let dialled = std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let _accepted = listener.accept().unwrap();
    let made = Conn {
        local: dialled.local_addr().unwrap(),
        peer: dialled.peer_addr().unwrap(),
    };
    assert_eq!(owner(made), Owner::Uid(uid));
    let back = Conn {
        local: made.peer,
        peer: made.local,
    };
    assert_eq!(owner(back), Owner::Uid(uid), "and from the other end");
    #[cfg(target_os = "macos")]
    {
        use std::net::{TcpListener, TcpStream};
        use std::sync::OnceLock;
        use tracing_subscriber::layer::{Context, Layer, SubscriberExt as _};

        struct AcceptOnMiss(TcpListener, OnceLock<TcpStream>);

        impl<S: tracing::Subscriber> Layer<S> for AcceptOnMiss {
            fn on_event(&self, event: &tracing::Event<'_>, _: Context<'_, S>) {
                let meta = event.metadata();
                // `waited` reports its remaining budget after a missed read.
                // Accept in that turn so fixture scheduling can't eat the window.
                if meta.target() == "uid" && meta.fields().field("left").is_some() {
                    self.1.get_or_init(|| self.0.accept().unwrap().0);
                }
            }
        }

        let client = TcpStream::connect(made.peer).unwrap();
        let queued = Conn {
            local: client.local_addr().unwrap(),
            peer: client.peer_addr().unwrap(),
        };
        let accept = AcceptOnMiss(listener.try_clone().unwrap(), OnceLock::new());
        let subscriber = tracing_subscriber::registry().with(accept);
        let seen = tracing::subscriber::with_default(subscriber, || owner(queued));
        assert_eq!(seen, Owner::Uid(uid), "accepted after the first miss");
        // A listener busy a moment: it accepts 300 ms on, past the 100 ms
        // the reader once looked for, and the end is still this account's.
        let late = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let late = Conn {
            local: late.local_addr().unwrap(),
            peer: late.peer_addr().unwrap(),
        };
        let busy = listener.try_clone().unwrap();
        let accepting = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(300));
            busy.accept().unwrap().0
        });
        assert_eq!(owner(late), Owner::Uid(uid), "accepted 300 ms on");
        let _late = accepting.join().unwrap();
        let never = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let never = Conn {
            local: never.local_addr().unwrap(),
            peer: never.peer_addr().unwrap(),
        };
        assert_eq!(owner(never), Owner::NotMine, "never accepted");
    }
}

/// A Python program, as its first argument says: `tcp` a listener on
/// 127.0.0.1, `two` the same with a child holding it too, `handoff` the
/// same with a child that doesn't, to which it hands each connection it
/// accepts, as Node cluster's primary does, the child writing `!` on it
/// once the parent has let go; `udp` a UDP socket bound to every address
/// alone, `reused` one with `SO_REUSEADDR`, `shared` one with
/// `SO_REUSEPORT`, `beside` one on 127.0.0.1 with
/// `SO_REUSEADDR` and `SO_REUSEPORT`, as F5 binds beside it on a Mac;
/// `dual` a UDP socket on every IPv6 address taking IPv4's too, `v6only`
/// one taking IPv6's alone; `reuseport` a TCP listener with `SO_REUSEPORT`,
/// and `joins` one that, the first connection it accepts, closes its
/// listener and prints `took`; `relisten` a listener that, sent `!` on a
/// connection it accepts, closes its listener and listens again on the
/// same port; `prefork` a listener a child accepts on, as a prefork server's
/// workers do; `forked` a listener that forks a child with each connection
/// it accepts, both holding it, the child writing `!` on it; `passed` one
/// that hands each, keeping its own, to a process it started and let go of,
/// so not its descendant, which writes `!` on it; on the port its second
/// argument names, else any. It prints its port and its child's pid (0 for
/// none), and keeps each connection it accepts.
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
const SERVE: &str = r#"
import os, socket, subprocess, sys, time
how, port = sys.argv[1], int(sys.argv[2] or 0)
# Windows has no fork: the child is started anew, each socket it holds
# handed it by WSADuplicateSocket (socket.share), and taken (`1` back)
# before the parent lets go of its own.
CHILD = """
import socket, sys, time
def take():
    n = int.from_bytes(sys.stdin.buffer.read(4), "big")
    held = socket.fromshare(sys.stdin.buffer.read(n))
    sys.stdout.buffer.write(b"1"); sys.stdout.flush()
    return held
s, kept = take() if sys.argv[1] != "handoff" else None, []
while sys.argv[1] == "handoff":
    kept.append(take())
    sys.stdin.buffer.read(1)
    kept[-1].send(b"!")
while sys.argv[1] == "prefork":
    kept.append(s.accept())
time.sleep(60)
"""
def hand(c, sock):
    data = sock.share(c.pid)
    c.stdin.write(len(data).to_bytes(4, "big") + data); c.stdin.flush()
    c.stdout.read(1)
def spawned(sock):
    c = subprocess.Popen([sys.executable, "-c", CHILD, how], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
    if sock:
        hand(c, sock)
    return c
udp = how in ("udp", "beside", "reused", "shared", "inflight", "dual", "v6only")
six = how in ("dual", "v6only")
s = socket.socket(socket.AF_INET6 if six else socket.AF_INET, socket.SOCK_DGRAM if udp else socket.SOCK_STREAM)
if six:
    s.setsockopt(socket.IPPROTO_IPV6, socket.IPV6_V6ONLY, how == "v6only")
if how in ("tcp", "two", "beside", "reused", "inflight", "relisten"):
    s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
if how in ("beside", "reuseport", "joins", "inflight", "shared"):
    s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEPORT, 1)
if how == "deferred":
    s.setsockopt(socket.IPPROTO_TCP, socket.TCP_DEFER_ACCEPT, 5)
s.bind(("::" if six else "0.0.0.0" if how in ("udp", "reused", "shared") else "127.0.0.1", port))
bound = s.getsockname()[1]
if not udp:
    s.listen(8)
if how == "inflight":
    kept, carrier = socket.socketpair()
    socket.send_fds(kept, [b"x"], [s.fileno()])
    s.close()
child = 0
if os.name == "nt" and how in ("two", "handoff", "prefork"):
    forked = spawned(None if how == "handoff" else s)
    child = forked.pid
elif how == "two":
    s.set_inheritable(True)
    ran, done = os.pipe()
    child = os.fork()
    if child == 0:
        os.close(ran)
        os.write(done, b"1")
        time.sleep(60)
        os._exit(0)
    os.close(done)
    os.read(ran, 1)
elif how == "handoff":
    near, far = socket.socketpair()
    child = os.fork()
    if child == 0:
        s.close()
        while True:
            _, fds, _, _ = socket.recv_fds(far, 1, 1)
            far.recv(1)
            os.write(fds[0], b"!")
elif how == "prefork":
    child = os.fork()
    while child == 0:
        taken = s.accept()
elif how == "passed":
    near, far = socket.socketpair()
    if os.fork() == 0:
        if os.fork() == 0:
            s.close()
            far.send(b"1")
            while True:
                _, fds, _, _ = socket.recv_fds(far, 1, 1)
                os.write(fds[0], b"!")
        os._exit(0)
    os.wait()
    near.recv(1)
print(bound, child, flush=True)
kept = []
while True:
    if udp or how == "prefork":
        time.sleep(60)
    kept.append(s.accept())
    if how == "forked" and os.fork() == 0:
        kept[-1][0].send(b"!")
        time.sleep(60)
        os._exit(0)
    if how == "passed":
        socket.send_fds(near, [b"x"], [kept[-1][0].fileno()])
    if how == "relisten":
        kept[-1][0].settimeout(1)
        try:
            again = kept[-1][0].recv(1) == b"!"
        except OSError:
            again = False
    if how == "relisten" and again:
        s.close()
        s = socket.socket()
        s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        s.bind(("127.0.0.1", bound))
        s.listen(8)
    if how == "handoff" and os.name == "nt":
        taken = kept.pop()[0]
        hand(forked, taken)
        taken.close()
        forked.stdin.write(b"!"); forked.stdin.flush()
    elif how == "handoff":
        taken = kept.pop()[0]
        socket.send_fds(near, [b"x"], [taken.fileno()])
        taken.close()
        near.send(b"!")
    if how == "joins":
        s.close()
        print("took", flush=True)
        time.sleep(60)
"#;

/// A running [`SERVE`], its port and its child's pid; its group killed
/// when dropped, its child with it.
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
struct Serving(std::process::Child, u16, u32);

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
impl Serving {
    fn new(how: &str, port: Option<u16>) -> Self {
        use std::io::BufRead as _;
        let port = port.map(|p| p.to_string()).unwrap_or_default();
        let mut python =
            std::process::Command::new(if cfg!(windows) { "python" } else { "python3" });
        let python = python
            .args(["-c", SERVE, how, &port])
            .stdout(std::process::Stdio::piped());
        // Its own group, killed whole when it drops; Windows kills its tree.
        #[cfg(unix)]
        let python = std::os::unix::process::CommandExt::process_group(python, 0);
        let mut python = python.spawn().expect("python3 runs here");
        let mut said = String::new();
        let out = python.stdout.take().unwrap();
        std::io::BufReader::new(out).read_line(&mut said).unwrap();
        let (port, child) = said.trim().split_once(' ').expect("a port and a pid");
        Self(python, port.parse().unwrap(), child.parse().unwrap())
    }

    /// The process it runs as, by its pid and start now.
    fn pid(&self) -> (u32, u64) {
        (self.0.id(), start(self.0.id()).expect("its start reads"))
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
impl Drop for Serving {
    fn drop(&mut self) {
        let id = self.0.id().to_string();
        #[cfg(unix)]
        let kill = std::process::Command::new("kill")
            .args(["-9", "--", &format!("-{id}")])
            .status();
        #[cfg(windows)]
        let kill = std::process::Command::new("taskkill")
            .args(["/T", "/F", "/PID", &id])
            .status();
        let _ = kill;
        let _ = self.0.wait();
    }
}

/// What `answering` reads of `at`'s port approved, with `pid` when given.
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn approved(
    raw: Raw,
    at: &Serving,
    pid: Option<(u32, u64)>,
) -> Result<binding::Approved, binding::Refused> {
    let read = answering(raw, at.1, pid.map(|p| p.0)).expect("the port reads");
    let chosen = pid.map(|(pid, start)| binding::Chosen::Process {
        pid,
        start,
        now: read.start,
        parents: read.parents.clone(),
    });
    binding::approve(&read.read, chosen.as_ref())
}

/// `at`'s TCP port dialled and read as the door reads it, then checked
/// against `approved`.
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn carried(approved: &binding::Approved, at: &Serving) -> Result<(), binding::Held> {
    carried_at(approved, at.1)
}

/// [`carried`], to `port`.
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn carried_at(approved: &binding::Approved, port: u16) -> Result<(), binding::Held> {
    let dialled = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    let conn = Conn {
        local: dialled.local_addr().unwrap(),
        peer: dialled.peer_addr().unwrap(),
    };
    let (read, took) = super::port(Raw::Tcp, port, Some(conn)).expect("the port reads");
    binding::check(Some(approved), &read, &took)
}

/// **A share's port is approved as it answers, and held once it changes**
/// (SHARE_BINDING §5.1-§5.3, §9), as this computer reads it: a Python
/// listener is shown as `python3` in this test's folder, approved with its
/// own pid and start, and a connection to it carried; started again on the
/// same port, the same command, it is held; with a stale start refused as
/// stopped; with a sibling's pid, which holds none of its sockets, refused
/// as another's. A listener its child holds too is approved by its parent's
/// pid, and a connection the child accepts carried. A UDP socket is
/// approved and its datagrams carried; one beside it on the same address
/// (F5) holds them. Planted, each watched failing: the holder check
/// skipped in `binding::approve` (the sibling's pid approved); on the Fedora
/// box, the cgroup check skipped in `binding::check` (an accept in another
/// cgroup carried, uid_tests.rs `a_listener_joined_by_reuseport...`).
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
#[test]
fn a_share_s_port_is_approved_as_it_answers_and_held_once_it_changes() {
    let one = Serving::new("tcp", None);
    let read = answering(Raw::Tcp, one.1, None).unwrap();
    let shown = format!("{:?}", read.shown);
    // python3 on Linux, Python on a Mac, python.exe on Windows.
    assert!(shown.to_lowercase().contains("python"), "{shown}");
    let approved = approved(Raw::Tcp, &one, Some(one.pid())).unwrap();
    assert_eq!(carried(&approved, &one), Ok(()));
    // A sibling of it, which holds none of its sockets, nor an ancestor of
    // them (this test is one: its child's sockets are its own to lend).
    let mut sleep = std::process::Command::new("sleep")
        .arg("30")
        .spawn()
        .unwrap();
    let sibling = (sleep.id(), start(sleep.id()).unwrap());
    let refused = super::tests::approved(Raw::Tcp, &one, Some(sibling));
    let _ = (sleep.kill(), sleep.wait());
    assert_eq!(refused, Err(binding::Refused::Another));
    let stale = (one.pid().0, one.pid().1 + 1);
    assert_eq!(
        super::tests::approved(Raw::Tcp, &one, Some(stale)),
        Err(binding::Refused::Stopped)
    );
    let port = one.1;
    drop(one);
    let again = Serving::new("tcp", Some(port));
    assert_eq!(
        carried(&approved, &again),
        Err(binding::Held::Another),
        "started again"
    );
    drop(again);
    let two = Serving::new("two", None);
    assert_ne!(two.2, 0, "a child");
    let parent = super::tests::approved(Raw::Tcp, &two, Some(two.pid())).unwrap();
    assert_eq!(carried(&parent, &two), Ok(()));
    drop(two);
    let udp = Serving::new("udp", None);
    let datagrams = super::tests::approved(Raw::Udp, &udp, Some(udp.pid())).unwrap();
    let (read, took) = super::port(Raw::Udp, udp.1, None).unwrap();
    assert_eq!(binding::check(Some(&datagrams), &read, &took), Ok(()));
    // A Mac lets a program of this account bind a more specific address
    // beside a wildcard UDP socket and take its datagrams (F5): it is read,
    // and holds them.
    #[cfg(target_os = "macos")]
    {
        let beside = Serving::new("beside", Some(udp.1));
        let (read, took) = super::port(Raw::Udp, udp.1, None).unwrap();
        assert_eq!(read.sockets.len(), 2, "both read: {read:?}");
        let held = binding::check(Some(&datagrams), &read, &took);
        assert_eq!(held, Err(binding::Held::Another), "a socket beside");
        drop(beside);
    }
    drop(udp);
}

/// **A connection its approved program hands to a process it started is
/// carried** (SHARE_BINDING_REVIEWS §7 #1; Node cluster's round-robin): a
/// listener on 127.0.0.1, approved by its pid, whose child holds no
/// listener; it hands the door's connection to the child, which says so on
/// it once its parent has let go, and the check made then finds the child
/// alone holding it, and carries it. Planted on this Mac, watched failing:
/// the acceptor alone compared, not its parents (held).
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
#[test]
fn a_connection_handed_to_a_process_its_program_started_is_carried() {
    use std::io::Read as _;
    let handoff = Serving::new("handoff", None);
    assert_ne!(handoff.2, 0, "a child");
    let approved = approved(Raw::Tcp, &handoff, Some(handoff.pid())).unwrap();
    let mut dialled = std::net::TcpStream::connect(("127.0.0.1", handoff.1)).unwrap();
    let conn = Conn {
        local: dialled.local_addr().unwrap(),
        peer: dialled.peer_addr().unwrap(),
    };
    dialled.read_exact(&mut [0; 1]).expect("the child has it");
    let (read, took) = port(Raw::Tcp, handoff.1, Some(conn)).expect("the port reads");
    let checked = binding::check(Some(&approved), &read, &took);
    assert_eq!(checked, Ok(()), "{took:?}");
}

/// **What took a connection is the one holder every other descends from**
/// (uid.rs `one_program`), each read with its parents, holder first: one
/// alone is itself; one with a process it started holding it too, the one;
/// with one not its descendant, none, as with siblings neither of which is
/// the other's, or one whose parents can't be read, or none. Planted, each
/// watched failing: one holder alone taken (the rule before, "with its
/// fork" none); the first holder taken (the fork's own lineage).
#[test]
fn what_took_a_connection_is_the_holder_every_other_descends_from() {
    let (server, forked, other) = (vec![2, 1], vec![3, 2, 1], vec![4, 1]);
    assert_eq!(one_program(&[server.clone()]), Some(&server), "alone");
    let both = [forked.clone(), server.clone()];
    assert_eq!(one_program(&both), Some(&server), "with its fork");
    assert_eq!(one_program(&[server.clone(), other]), None, "another's");
    assert_eq!(one_program(&[forked, vec![5, 2, 1]]), None, "siblings");
    assert_eq!(one_program(&[server, vec![]]), None, "one unread");
    assert_eq!(one_program::<u32>(&[]), None, "none");
}

/// **A connection the approved program and its fork both hold is carried;
/// one it hands a process not its descendant is not** (uid.rs
/// `one_program`): a Mac reads every process of this account holding the
/// door's connection. A server that forks with each connection holds it
/// beside the fork; a program that starts another between its accept and
/// its close-on-exec (mio's on a Mac) hands it that one for its life (the
/// browser suite's door read two holders and refused, 2026-12-04). The
/// connection is read once the second holder has written on it, so both
/// hold it; the fork's is carried as its parent's, the handed one's said
/// unread, as before. Planted, each watched failing: one holder alone taken
/// (the fork's read "no single program", as the browser suite's was); the
/// first holder by pid taken (the handed one's carried).
#[cfg(target_os = "macos")]
#[test]
fn a_connection_the_program_s_fork_holds_too_is_carried_and_another_s_not() {
    use std::io::Read as _;
    let read = |how| {
        let at = Serving::new(how, None);
        let approved = approved(Raw::Tcp, &at, Some(at.pid())).unwrap();
        let mut dialled = std::net::TcpStream::connect(("127.0.0.1", at.1)).unwrap();
        let conn = Conn {
            local: dialled.local_addr().unwrap(),
            peer: dialled.peer_addr().unwrap(),
        };
        dialled
            .read_exact(&mut [0; 1])
            .expect("the second holder has it");
        let read = port(Raw::Tcp, at.1, Some(conn));
        (read, approved, at.pid())
    };
    let (forked, approved, server) = read("forked");
    let (now, took) = forked.expect("its fork's holding read");
    assert!(
        matches!(&took, Took::Lineage(up) if up[0] == server),
        "{took:?}"
    );
    assert_eq!(binding::check(Some(&approved), &now, &took), Ok(()));
    let (passed, ..) = read("passed");
    let unread = "no single program of this account can be read taking the connection";
    assert_eq!(passed.map(|_| ()), Err(Unread::Failed(unread)));
}

/// **A listener the approved process makes again on the port is held, and
/// a prefork worker's accept is carried** (SHARE_BINDING_REVIEWS §9 #1): a
/// TCP socket is approved by an id that lasts its life, Linux's cookie and
/// a Mac's generation count, so a program that closes its listener and
/// listens again on the same port, as Podman's gvproxy does for each new
/// container, is held once it does; the listener a prefork server's child
/// accepts on, approved by its parent's pid, carries what the child
/// accepts. Planted, watched failing on this Mac: a Mac's TCP read not
/// lasting (the new listener carried, as the same process's).
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
#[test]
fn a_listener_the_approved_process_makes_again_is_held() {
    // Windows's tables give no socket an id that lasts: its process, by pid
    // and birth, is the identity (uid.rs, demo/runs/windows-socket-probe/),
    // so there its new listener is carried as its own, and the prefork half
    // alone is judged.
    #[cfg(not(windows))]
    relistened();
    let prefork = Serving::new("prefork", None);
    assert_ne!(prefork.2, 0, "a worker");
    let parent = super::tests::approved(Raw::Tcp, &prefork, Some(prefork.pid())).unwrap();
    assert_eq!(carried(&parent, &prefork), Ok(()), "a worker's accept");
}

/// The listener the approved process makes again, held.
#[cfg(not(windows))]
fn relistened() {
    let one = Serving::new("relisten", None);
    let approved = approved(Raw::Tcp, &one, Some(one.pid())).unwrap();
    let mut asked = std::net::TcpStream::connect(("127.0.0.1", one.1)).unwrap();
    std::io::Write::write_all(&mut asked, b"!").unwrap();
    let made = |r: &binding::Read| r.sockets.iter().any(|s| !approved.sockets.contains(&s.id));
    let (began, mut again) = (std::time::Instant::now(), false);
    while !again && began.elapsed() < timing::HANG_GUARD {
        std::thread::sleep(std::time::Duration::from_millis(10));
        again = port(Raw::Tcp, one.1, None).is_ok_and(|(read, _)| made(&read));
    }
    assert!(again, "it listens again, inside the hang guard");
    assert_eq!(
        carried(&approved, &one),
        Err(binding::Held::Another),
        "the same process's new listener"
    );
}

/// **A Mac's TCP sockets are read in this boot** (SHARE_BINDING_REVIEWS §9
/// #1): its generation counts start again when the Mac does, so an approval
/// names its boot, `kern.bootsessionuuid`'s first 64 bits, as Linux's names
/// its boot id's; one made in a boot read as another is held. Planted,
/// watched failing: a boot reader answering one value for every boot (an
/// approval from another boot carried).
#[cfg(target_os = "macos")]
#[test]
fn a_mac_s_tcp_sockets_are_read_in_this_boot() {
    let one = Serving::new("tcp", None);
    let mut approved = approved(Raw::Tcp, &one, Some(one.pid())).unwrap();
    assert_eq!(carried(&approved, &one), Ok(()), "this boot's");
    let this = approved.boot;
    approved.boot = Some(0);
    assert_eq!(
        carried(&approved, &one),
        Err(binding::Held::Another),
        "another boot's"
    );
    let said = std::process::Command::new("sysctl")
        .args(["-n", "kern.bootsessionuuid"])
        .output()
        .unwrap();
    assert_eq!(this, boot(&String::from_utf8_lossy(&said.stdout)));
}

/// **A process that runs a setuid program while a share's port is read is
/// passed over, and the share is approved and carried** (SHARE_BINDING
/// §5.1, §5.2): a Python listener is approved by its pid and a connection
/// to it carried, while a shell of this account's, listed by the approval's
/// scan, runs `/usr/bin/top`, setuid root, between that listing and the
/// reading of its files, so libproc refuses them EPERM, as it refused
/// `/bin/ps` run by the whole check while a scan read (2026-12-04). The
/// shell is told to run `top` as the scan's listing is traced, and the scan
/// held there until libproc refuses the shell, so it is read as root's
/// every time. Planted on this Mac, watched failing: EPERM not passed over
/// ("this account's programs can't be read").
#[cfg(target_os = "macos")]
#[test]
fn a_process_that_runs_a_setuid_program_while_read_is_passed_over() {
    use std::io::Write as _;
    use std::process::{Child, ChildStdin, Command, Stdio};
    use std::sync::OnceLock;
    use tracing_subscriber::layer::{Context, Layer, SubscriberExt as _};

    /// A shell that runs `top` once it reads a line; killed when dropped.
    struct Shell(Child);

    impl Drop for Shell {
        fn drop(&mut self) {
            let _ = (self.0.kill(), self.0.wait());
        }
    }

    /// At the first listing of this account's processes, the shell at the
    /// pid told on its input to run `top`, and the scan held until libproc
    /// refuses the shell.
    struct RunsTop(ChildStdin, i32, OnceLock<()>);

    impl<S: tracing::Subscriber> Layer<S> for RunsTop {
        fn on_event(&self, event: &tracing::Event<'_>, _: Context<'_, S>) {
            let meta = event.metadata();
            if meta.target() != "uid" || meta.fields().field("processes").is_none() {
                return;
            }
            self.2.get_or_init(|| {
                (&self.0).write_all(b"go\n").unwrap();
                let refused = || {
                    let files = mac::kernel(mac::Ask::Files(self.1));
                    files.is_err_and(|e| e.raw_os_error() == Some(1))
                };
                let began = std::time::Instant::now();
                while !refused() && began.elapsed() < timing::HANG_GUARD {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
                assert!(
                    refused(),
                    "the shell runs top, refused, inside the hang guard"
                );
            });
        }
    }

    let mut shell = Command::new("/bin/sh")
        .args(["-c", "read go && exec /usr/bin/top -l 0 -s 5"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let tell = shell.stdin.take().unwrap();
    let shell = Shell(shell);
    let pid = i32::try_from(shell.0.id()).unwrap();
    let listed = mac::kernel(mac::Ask::Pids(mine().unwrap())).unwrap();
    let ours = listed.chunks_exact(4).any(|p| p == pid.to_ne_bytes());
    assert!(ours, "the shell is listed as this account's");
    let one = Serving::new("tcp", None);
    let subscriber = tracing_subscriber::registry().with(RunsTop(tell, pid, OnceLock::new()));
    tracing::subscriber::with_default(subscriber, || {
        let approved = approved(Raw::Tcp, &one, Some(one.pid())).unwrap();
        assert_eq!(carried(&approved, &one), Ok(()));
    });
    let now = mac::kernel(mac::Ask::Files(pid)).map_err(|e| e.raw_os_error());
    assert_eq!(now.err(), Some(Some(1)), "the shell runs top now, refused");
}

/// **A new container behind Podman's forwarder is held** (SHARE_BINDING_REVIEWS
/// §9 #1): on a Mac what answers on a container's published port is Podman's
/// gvproxy, one process for every container; a container lent on
/// `127.0.0.1:P:80` is approved by the listener gvproxy holds for it, so
/// another container run on P after it is held. Needs Podman's machine and
/// busybox; the containers it runs are removed.
#[cfg(target_os = "macos")]
#[test]
#[ignore = "run by name by scripts/check.sh: podman forwarder, on a Mac with Podman's machine running"]
fn a_new_container_behind_podman_s_forwarder_is_held() {
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = free.local_addr().unwrap().port();
    drop(free);
    let published = format!("127.0.0.1:{port}:80");
    let run = |name: &str, does: &[&str]| {
        let _ = std::process::Command::new("podman")
            .args(["rm", "-f", name])
            .output();
        let ran = std::process::Command::new("podman")
            .args([
                "run",
                "-d",
                "--name",
                name,
                "-p",
                &published,
                "docker.io/library/busybox",
            ])
            .args(does)
            .output()
            .unwrap();
        assert!(ran.status.success(), "{ran:?}");
        let up = (0..100).find(|_| {
            std::thread::sleep(std::time::Duration::from_millis(100));
            answering(Raw::Tcp, port, None).is_ok_and(|a| !a.read.sockets.is_empty())
        });
        assert!(up.is_some(), "{name} answers on {port}");
    };
    let gone = |name: &str| {
        let _ = std::process::Command::new("podman")
            .args(["rm", "-f", name])
            .output();
    };
    run("svrngs-uid-test-a", &["httpd", "-f", "-p", "80"]);
    let read = answering(Raw::Tcp, port, None).unwrap();
    eprintln!("first: {:?} shown {:?}", read.read, read.shown);
    let first = binding::approve(&read.read, None).unwrap();
    let carried_first = carried_at(&first, port);
    gone("svrngs-uid-test-a");
    run(
        "svrngs-uid-test-b",
        &["sh", "-c", "while true; do echo other | nc -l -p 80; done"],
    );
    let read = answering(Raw::Tcp, port, None).unwrap();
    eprintln!("second: {:?} shown {:?}", read.read, read.shown);
    let carried_second = carried_at(&first, port);
    gone("svrngs-uid-test-b");
    assert_eq!(carried_first, Ok(()), "the container approved");
    assert_eq!(
        carried_second,
        Err(binding::Held::Another),
        "the container after it"
    );
}

/// **A connected UDP socket is read with the one address it is connected
/// to** (eudoxia `Socket::peer`), on Linux by sock_diag's `idiag_dst` and
/// `idiag_dport`, so a server's socket for one of svrngs's flows is known by
/// it, and one connected to nothing is read so; a Mac's read can't tell.
/// Planted, watched failing on the Fedora box: `peer` left unread on Linux.
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
#[test]
fn a_connected_udp_socket_is_read_with_its_peer() {
    let far = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let near = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    near.connect(far.local_addr().unwrap()).unwrap();
    let peer = |s: &std::net::UdpSocket| {
        let (read, _) = port(Raw::Udp, s.local_addr().unwrap().port(), None).unwrap();
        read.sockets.first().map(|s| s.peer)
    };
    let linux = cfg!(target_os = "linux");
    let (connected, unconnected) = match linux {
        true => (
            binding::Peer::To(far.local_addr().unwrap()),
            binding::Peer::Unconnected,
        ),
        false => (binding::Peer::Unread, binding::Peer::Unread),
    };
    assert_eq!(peer(&near), Some(connected), "connected");
    assert_eq!(peer(&far), Some(unconnected), "not connected");
}

/// **A connected socket names a flow only where its cgroup names its
/// program, and only of this account** (SHARE_BINDING_REVIEWS §10 A): its
/// peer is read where svrngs runs in a cgroup v2 of its own and the socket
/// is this account's, else unread, so a check of a flow holds it; one
/// connected to nothing there is read so, and a check of a flow beside it is
/// unjudged. Planted, each watched failing: the cgroup asked of nothing (one
/// of this account's on a cgroup v1 computer carried); the account asked of
/// nothing (another account's in the approved cgroup carried).
#[test]
fn a_connected_socket_names_a_flow_only_as_this_account_s_in_its_own_cgroup() {
    let connected = |uid| diag::Diag {
        state: 7,
        local: at("127.0.0.1:3000"),
        peer: at("127.0.0.1:40000"),
        uid,
        inode: 9,
        cookie: 2,
        cgroup: Some(4),
        v6only: false,
    };
    let v2 = "0::/user.slice/user-1000.slice/session-2.scope\n";
    let flow = binding::Took::Flow {
        named: [at("127.0.0.1:40000")].into(),
        new: [at("127.0.0.1:40000")].into(),
    };
    let socket = |id, peer| binding::Socket {
        id,
        cgroup: Some(4),
        holders: Default::default(),
        at: "127.0.0.1".parse().unwrap(),
        dual: false,
        peer,
    };
    let read = |peer| binding::Read {
        boot: None,
        lasting: true,
        sockets: vec![socket(1, binding::Peer::Unread), socket(2, peer)],
        unlisted: false,
    };
    let approved = binding::approve(&read(binding::Peer::Unread), None).unwrap();
    let approved = binding::Approved {
        sockets: [1].into(),
        ..approved
    };
    let carried = |d: &diag::Diag, cgroups| {
        let peer = peer(d, Raw::Udp, cgroups, Some(1000));
        binding::check(Some(&approved), &read(peer), &flow)
    };
    assert_eq!(
        carried(&connected(1000), v2),
        Ok(()),
        "this account's, in its cgroup"
    );
    let v1 = "12:pids:/user.slice\n1:name=systemd:/user.slice/session-2.scope\n";
    for (case, d, cgroups) in [
        ("cgroup v1 alone", connected(1000), v1),
        (
            "every program in the root cgroup",
            connected(1000),
            "0::/\n",
        ),
        ("another account's", connected(1001), v2),
    ] {
        assert_eq!(carried(&d, cgroups), Err(binding::Held::Another), "{case}");
    }
    assert_eq!(
        peer(&connected(1000), Raw::Tcp, v2, Some(1000)),
        binding::Peer::Unread,
        "TCP"
    );
    // Connected to nothing, between a server's bind and its connect: read
    // so only as this account's in its cgroup, and judged unjudged there.
    let unconnected = |uid| diag::Diag {
        peer: at("0.0.0.0:0"),
        ..connected(uid)
    };
    let window = |d: &diag::Diag, cgroups| {
        let peer = peer(d, Raw::Udp, cgroups, Some(1000));
        (peer, binding::check(Some(&approved), &read(peer), &flow))
    };
    let unjudged = (binding::Peer::Unconnected, Err(binding::Held::Unjudged));
    assert_eq!(
        window(&unconnected(1000), v2),
        unjudged,
        "this account's, connecting"
    );
    let unread = (binding::Peer::Unread, Err(binding::Held::Another));
    assert_eq!(window(&unconnected(1001), v2), unread, "another account's");
    assert_eq!(window(&unconnected(1000), v1), unread, "cgroup v1 alone");
    // Mid-connect: a UDP connect sets the address before the port, so a read
    // between the two sees an address and port 0. It is connecting too.
    let midway = |uid| diag::Diag {
        peer: at("127.0.0.1:0"),
        ..connected(uid)
    };
    assert_eq!(
        window(&midway(1000), v2),
        unjudged,
        "this account's, midway"
    );
    assert_eq!(
        window(&midway(1001), v2),
        unread,
        "another account's, midway"
    );
}

/// **A UDP socket on every IPv6 address is reached at 127.0.0.1 when it
/// takes IPv4's too, and at ::1 when it doesn't** (SHARE_BINDING_REVIEWS §7
/// #2), as this computer reads it: sock_diag's `INET_DIAG_SKV6ONLY` on
/// Linux, libproc's `insi_vflag` on a Mac; the dual one's datagrams are
/// carried. Planted, each watched failing: on this Mac, the approval's
/// libproc read skipped (the IPv6-only one reached at 127.0.0.1); on the
/// Fedora box, `INET_DIAG_SKV6ONLY` not read (the same).
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
#[test]
fn a_udp_socket_on_every_ipv6_address_is_reached_as_it_takes_ipv4_or_not() {
    let dual = Serving::new("dual", None);
    let approved = approved(Raw::Udp, &dual, Some(dual.pid())).unwrap();
    assert_eq!(approved.at.to_string(), "127.0.0.1", "dual");
    let (read, took) = port(Raw::Udp, dual.1, None).unwrap();
    assert_eq!(binding::check(Some(&approved), &read, &took), Ok(()));
    let alone = Serving::new("v6only", None);
    let approved = super::tests::approved(Raw::Udp, &alone, None).unwrap();
    assert_eq!(approved.at.to_string(), "::1", "IPv6 alone");
}

/// **On a Mac, a UDP socket on every address that lets others bind beside
/// it isn't approved** (SHARE_BINDING_REVIEWS §9 #2): another account may
/// bind beside it there (in_pcb.c:1016-1031), and the Mac's read lists only
/// this account's sockets, so `share` refuses it, saying to listen on
/// 127.0.0.1 for svrngs. One on every address alone, and one on 127.0.0.1
/// with `SO_REUSEPORT`, beside which no other account can bind, are
/// approved. Planted, each watched failing: the options read at 186, not
/// 188 (the shared one approved); the address not asked (the one on
/// 127.0.0.1 refused); `share::approve` not asking (the shared one
/// approved).
#[cfg(target_os = "macos")]
#[test]
fn a_udp_socket_others_may_bind_beside_isn_t_approved_on_a_mac() {
    let said = |how| {
        let at = Serving::new(how, None);
        let read = answering(Raw::Udp, at.1, None).expect("the port reads");
        let port = std::num::NonZeroU16::new(at.1).unwrap();
        let approved = crate::share::approve((port, Raw::Udp), Ok(read), None, None);
        approved
            .map(|_| ())
            .map_err(|e| e.to_string().replace(&at.1.to_string(), "P"))
    };
    let refused = "svrngs can't share UDP port P: the program there listens on every address and lets other programs listen on the port beside it, so on a Mac svrngs can't keep the share to it alone. Have it listen on 127.0.0.1 for svrngs, then share it again.";
    assert_eq!(
        said("shared"),
        Err(refused.into()),
        "0.0.0.0 with SO_REUSEPORT"
    );
    assert_eq!(said("udp"), Ok(()), "0.0.0.0 alone");
    assert_eq!(said("beside"), Ok(()), "127.0.0.1 with SO_REUSEPORT");
}

/// `how` [`SERVE`] on `port`, run in a systemd user scope of its own, so in
/// a cgroup of its own, and its lines.
#[cfg(target_os = "linux")]
fn scoped(how: &str, port: u16) -> (std::process::Child, std::sync::mpsc::Receiver<String>) {
    use std::io::BufRead as _;
    let mut child = std::process::Command::new("systemd-run")
        .args([
            "--user",
            "--scope",
            "-q",
            "python3",
            "-c",
            SERVE,
            how,
            &port.to_string(),
        ])
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("systemd-run runs here");
    let (tell, told) = std::sync::mpsc::channel();
    let out = std::io::BufReader::new(child.stdout.take().unwrap());
    std::thread::spawn(move || {
        out.lines()
            .map_while(Result::ok)
            .for_each(|l| drop(tell.send(l)))
    });
    told.recv_timeout(std::time::Duration::from_secs(10))
        .expect("it listens");
    (child, told)
}

/// **On Linux a listener that joins with `SO_REUSEPORT` is held, and so is a
/// connection it took before it closed** (SHARE_BINDING §5.2 (a) and (b),
/// §9): A listens with `SO_REUSEPORT` in a scope of its own and is approved;
/// B joins in another scope: its listener is read, and a connection is
/// held by (a). B, having taken a connection, closes its listener: the
/// door's check of that connection, made after it, finds only A listening,
/// and holds it by (b), the cgroup B's. The pause between connect and check
/// is this test's own: it checks once B says it took the connection.
/// Planted, watched failing on the Fedora box: the cgroup check skipped in
/// `binding::check` (B's connection carried).
#[cfg(target_os = "linux")]
#[test]
#[ignore = "run by name by scripts/check.sh: keeper e2e, in the gate image"]
fn a_listener_joining_with_reuseport_is_held_and_so_is_its_accept() {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let (mut a, _) = scoped("reuseport", port);
    let approved = binding::approve(&answering(Raw::Tcp, port, None).unwrap().read, None).unwrap();
    let (mut b, took) = scoped("joins", port);
    let dial = || {
        let dialled = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        let conn = Conn {
            local: dialled.local_addr().unwrap(),
            peer: dialled.peer_addr().unwrap(),
        };
        (dialled, conn)
    };
    // Read before any connection, which B would take and then close on.
    let (read, by) = super::port(Raw::Tcp, port, None).unwrap();
    assert_eq!(read.sockets.len(), 2, "both listeners read");
    let joined = binding::check(Some(&approved), &read, &by);
    assert_eq!(joined, Err(binding::Held::Another), "(a)");
    let wait = std::time::Duration::from_millis(300);
    let mut held = None;
    for _ in 0..64 {
        let (dialled, conn) = dial();
        if took.recv_timeout(wait).is_ok() {
            let (read, by) = super::port(Raw::Tcp, port, Some(conn)).unwrap();
            assert_eq!(read.sockets.len(), 1, "B's listener closed: {read:?}");
            held = Some((binding::check(Some(&approved), &read, &by), dialled));
            break;
        }
    }
    let _ = (a.kill(), b.kill(), a.wait(), b.wait());
    let (held, _dialled) = held.expect("B took a connection within 64");
    assert_eq!(
        held,
        Err(binding::Held::Another),
        "(b): accepted in B's cgroup"
    );
}

/// **On Linux a server that waits on the first bytes is carried**
/// (SHARE_BINDING_REVIEWS §6 #5): a listener with `TCP_DEFER_ACCEPT` keeps
/// the door's connection a request until data comes (tcp_minisocks.c
/// `tcp_check_req`), listed in SYN-RECV with no cgroup; approved alone on
/// its port, it is read as the listener's to take ([`Took::Waiting`]) and
/// carried, and the bytes reach it. Planted, watched failing on the Fedora
/// box: a request taken for an unread cgroup (held unjudged, as before).
#[cfg(target_os = "linux")]
#[test]
fn a_server_waiting_on_the_first_bytes_is_carried_on_linux() {
    use std::io::Write as _;
    let deferred = Serving::new("deferred", None);
    let read = answering(Raw::Tcp, deferred.1, None).unwrap().read;
    let approved = binding::approve(&read, None).unwrap();
    let mut dialled = std::net::TcpStream::connect(("127.0.0.1", deferred.1)).unwrap();
    let conn = Conn {
        local: dialled.local_addr().unwrap(),
        peer: dialled.peer_addr().unwrap(),
    };
    let (now, took) = super::port(Raw::Tcp, deferred.1, Some(conn)).unwrap();
    assert_eq!(took, Took::Waiting);
    assert_eq!(binding::check(Some(&approved), &now, &took), Ok(()));
    dialled.write_all(b"GET").unwrap();
}

/// A listener on `port` with `SO_REUSEPORT` and `TCP_DEFER_ACCEPT`, run in a
/// systemd user scope of its own, as its stdin says: `listen`, `shut`
/// (`shutdown`, which stops it listening and keeps it bound), and `take`
/// (accept, and say what came first). Each said back once done.
#[cfg(target_os = "linux")]
const CYCLE: &str = r#"
import socket, sys
s = socket.socket()
s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEPORT, 1)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_DEFER_ACCEPT, 5)
s.bind(("127.0.0.1", int(sys.argv[1])))
print("bound", flush=True)
for line in sys.stdin:
    said = line.strip()
    if said == "listen":
        s.listen(8)
    elif said == "shut":
        s.shutdown(socket.SHUT_RD)
    elif said == "take":
        c, _ = s.accept()
        c.settimeout(5)
        said = "took " + c.recv(64).decode()
    print(said, flush=True)
"#;

/// [`CYCLE`] on `port`: a function that tells it a word and waits for it
/// said back, and its process, to kill.
#[cfg(target_os = "linux")]
fn cycling(port: u16) -> (impl FnMut(&str) -> String, std::process::Child) {
    use std::io::{BufRead as _, Write as _};
    let mut child = std::process::Command::new("systemd-run")
        .args([
            "--user",
            "--scope",
            "-q",
            "python3",
            "-c",
            CYCLE,
            &port.to_string(),
        ])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("systemd-run runs here");
    let mut told = std::io::BufReader::new(child.stdout.take().unwrap()).lines();
    let mut stdin = child.stdin.take().unwrap();
    assert_eq!(told.next().unwrap().unwrap(), "bound");
    let tell = move |word: &str| {
        writeln!(stdin, "{word}").unwrap();
        told.next().unwrap().unwrap()
    };
    (tell, child)
}

/// **On Linux a listener that stopped listening is read, since it may take
/// the door's waiting connection when it listens again**
/// (SHARE_BINDING_REVIEWS §6 #5): A and B, `SO_REUSEPORT` and
/// `TCP_DEFER_ACCEPT`, each in a scope of its own; A approved. A stops
/// listening, B listens alone, and the door connects: its handshake reaches
/// B, and waits. B stops listening and A listens again: the check, made
/// now, reads A listening and B bound, and holds it. Had it carried, B
/// listening again takes the door's bytes: a request is made a socket by
/// the listener its handshake reached once that one listens (tcp_ipv4.c
/// `tcp_v4_rcv`), which this test shows. Planted, watched failing on the
/// Fedora box: bound sockets left out of the read (the check carried).
#[cfg(target_os = "linux")]
#[test]
#[ignore = "run by name by scripts/check.sh: keeper e2e, in the gate image"]
fn a_listener_that_stopped_listening_is_read_since_it_may_listen_again() {
    use std::io::Write as _;
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = free.local_addr().unwrap().port();
    drop(free);
    let (mut a, mut a_runs) = cycling(port);
    a("listen");
    let approved = binding::approve(&super::port(Raw::Tcp, port, None).unwrap().0, None);
    let approved = approved.unwrap();
    let (mut b, mut b_runs) = cycling(port);
    a("shut");
    b("listen");
    let mut dialled = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    let conn = Conn {
        local: dialled.local_addr().unwrap(),
        peer: dialled.peer_addr().unwrap(),
    };
    b("shut");
    a("listen");
    let (read, took) = super::port(Raw::Tcp, port, Some(conn)).unwrap();
    let checked = binding::check(Some(&approved), &read, &took);
    b("listen");
    dialled.write_all(b"GET").unwrap();
    let taken = b("take");
    let _ = (a_runs.kill(), b_runs.kill(), a_runs.wait(), b_runs.wait());
    assert_eq!(took, Took::Waiting);
    assert_eq!(read.sockets.len(), 2, "A listening, B bound: {read:?}");
    assert_eq!(checked, Err(binding::Held::Another));
    assert_eq!(
        taken, "took GET",
        "B, listening again, took the door's bytes"
    );
}

/// **A computer keeps its programs in cgroup v2 when `/proc/self/cgroup`
/// has a `0::` line, and its kernel lists bound sockets from 6.8**
/// (SHARE_BINDING_REVIEWS §6 #5, #11b): v2 alone and v1 beside v2 do, v1
/// alone doesn't; 6.8 and later list them, 6.7 and what can't be read
/// don't. Planted, each watched failing: any line taken for v2 (v1 alone
/// judged by its root cgroup); 6.7 taken for one that lists them.
#[test]
fn a_computer_s_cgroups_and_kernel_are_read_from_their_files() {
    assert!(super::cgroups_v2(
        "0::/user.slice/user-1000.slice/session-2.scope\n"
    ));
    assert!(super::cgroups_v2(
        "12:pids:/user.slice\n1:name=systemd:/user.slice\n0::/user.slice\n"
    ));
    assert!(!super::cgroups_v2(
        "12:pids:/user.slice\n1:name=systemd:/user.slice\n"
    ));
    assert!(!super::cgroups_v2(""));
    assert!(super::lists_bound("7.3.3-200.fc43.x86_64\n"));
    assert!(super::lists_bound("6.8.0-31-generic\n"));
    assert!(!super::lists_bound("6.7.12-200.fc39.x86_64\n"));
    assert!(!super::lists_bound("5.14.0-427.el9.x86_64\n"));
    assert!(!super::lists_bound(""));
}

/// **On Linux another account's listener is approved by its cookie** (§9,
/// A3): Python listening as a uid of this account's subordinate range
/// (/etc/subuid), as `unshare --map-auto` gives it without root: read with
/// its uid, shown as its account, approved by cookie and cgroup, and a
/// connection to it carried; approved with another cookie, held. Planted,
/// watched failing on the Fedora box, at systemd-resolved's listener on
/// 5355 that it read before: the cookie compare skipped in
/// `binding::check` (the other cookie carried).
#[cfg(target_os = "linux")]
#[test]
#[ignore = "run by name by scripts/check.sh: linux host, in the gate image"]
fn another_account_s_listener_is_approved_by_its_cookie() {
    use std::io::BufRead as _;
    let theirs = [
        "--map-auto",
        "--map-root-user",
        "setpriv",
        "--reuid=1",
        "--regid=1",
        "--clear-groups",
    ];
    let listen = "import socket, sys\ns = socket.socket()\ns.bind(('127.0.0.1', 0))\ns.listen()\nprint(s.getsockname()[1], flush=True)\nsys.stdin.read()";
    let mut python = std::process::Command::new("unshare")
        .args(theirs)
        .args(["python3", "-I", "-c", listen])
        .current_dir("/")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("unshare runs");
    let mut port = String::new();
    std::io::BufReader::new(python.stdout.take().unwrap())
        .read_line(&mut port)
        .unwrap();
    let port: u16 = port
        .trim()
        .parse()
        .unwrap_or_else(|_| panic!("no port: {port:?}"));
    let read = answering(Raw::Tcp, port, None).expect("its port reads");
    assert!(!read.read.sockets.is_empty(), "it listens on {port}");
    assert!(
        format!("{:?}", read.shown).contains("Account"),
        "{:?}",
        read.shown
    );
    let mut approved = binding::approve(&read.read, None).unwrap();
    let dialled = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    let conn = Conn {
        local: dialled.local_addr().unwrap(),
        peer: dialled.peer_addr().unwrap(),
    };
    let (now, took) = super::port(Raw::Tcp, port, Some(conn)).unwrap();
    // Its stdin closed, it ends, read or not.
    drop(python.stdin.take());
    let _ = python.wait();
    assert_eq!(binding::check(Some(&approved), &now, &took), Ok(()));
    approved.sockets = approved.sockets.iter().map(|c| c + 1).collect();
    assert_eq!(
        binding::check(Some(&approved), &now, &took),
        Err(binding::Held::Another)
    );
}

/// **What the checks of a datagram cost** (SHARE_BINDING §5.2, §10): a UDP
/// socket alone on a port, read and checked twice per datagram, as the door
/// does before and after each, at 60 and 200 datagrams a second for five
/// seconds each: the time each read takes, and the share of a processor
/// they use. Printed, not asserted: run with `--nocapture`.
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
#[test]
#[ignore = "an instrument: measures for seconds; run with --nocapture"]
#[expect(clippy::disallowed_methods, reason = "a measurement's own clock")]
fn what_the_checks_of_a_datagram_cost() {
    let service = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let port = service.local_addr().unwrap().port();
    let approved = binding::approve(&super::port(Raw::Udp, port, None).unwrap().0, None).unwrap();
    for rate in [60u32, 200] {
        let (mut took, began) = (Vec::new(), std::time::Instant::now());
        let every = std::time::Duration::from_secs(1) / rate;
        while began.elapsed() < std::time::Duration::from_secs(5) {
            let at = std::time::Instant::now();
            for _ in 0..2 {
                let (read, by) = super::port(Raw::Udp, port, None).unwrap();
                assert_eq!(binding::check(Some(&approved), &read, &by), Ok(()));
            }
            took.push(at.elapsed());
            std::thread::sleep(every.saturating_sub(at.elapsed()));
        }
        took.sort();
        let (n, spent) = (took.len(), took.iter().sum::<std::time::Duration>());
        let (median, p99) = (took[n / 2], took[n * 99 / 100]);
        let busy = spent.as_secs_f64() / began.elapsed().as_secs_f64() * 100.0;
        println!("{rate}/s: {n} datagrams, both checks median {median:?}, p99 {p99:?}, {busy:.1}% of a processor");
    }
}

/// An ntstat message: its context, its type, and what follows its head.
fn stat_message(context: u64, kind: u32, body: &[u8]) -> Vec<u8> {
    let len = u16::try_from(16 + body.len()).unwrap();
    [
        &context.to_ne_bytes()[..],
        &kind.to_ne_bytes(),
        &len.to_ne_bytes(),
        &[0, 0],
        body,
    ]
    .concat()
}

/// A UDP socket's `SRC_DESC` (10003), `srcref` its reference: a
/// descriptor of `len` bytes, its local address `at` (a `sockaddr_in`'s or
/// `sockaddr_in6`'s bytes), the last to use it `pid` with unique id `upid`,
/// of account `uid`.
fn described(srcref: u64, at: &[u8], (pid, uid, upid): (u32, u32, u64), len: usize) -> Vec<u8> {
    let mut d = vec![0u8; len];
    d[..8].copy_from_slice(&upid.to_ne_bytes());
    d[56..56 + at.len()].copy_from_slice(at);
    d[128..132].copy_from_slice(&pid.to_ne_bytes());
    if len >= 272 {
        d[268..272].copy_from_slice(&uid.to_ne_bytes());
    }
    let head = [
        &srcref.to_ne_bytes()[..],
        &[0; 8],
        &4u32.to_ne_bytes(),
        &[0; 4],
    ]
    .concat();
    stat_message(0, 10003, &[head, d].concat())
}

/// A `sockaddr_in` of `ip` and `port`.
fn v4(ip: [u8; 4], port: u16) -> Vec<u8> {
    [&[16, 2][..], &port.to_be_bytes(), &ip, &[0; 8]].concat()
}

/// What `Ask::Stats` reads: the room given, then each record, its length first.
fn stats_answer(room: u32, records: &[Vec<u8>]) -> Vec<u8> {
    let framed = records
        .iter()
        .map(|r| [&u32::try_from(r.len()).unwrap().to_ne_bytes()[..], r].concat());
    [room.to_ne_bytes().to_vec()]
        .into_iter()
        .chain(framed)
        .collect::<Vec<_>>()
        .concat()
}

/// **ntstat's answer is read where it holds it, and nothing else is taken
/// for one** (SHARE_BINDING_UDP §4.6; ntstat.h:518-555, :977-1068): each
/// UDP socket's local address, last process by pid and unique id, and
/// account; and why it can't be told, so the share holds: no end, an error
/// answered, a descriptor of another length, a message past its record, an
/// address of no family, more read than ¾ of the room less 4 KiB, and no
/// canary, svrngs's own unbound socket, found with its pid, uid and unique
/// id. Planted, each watched failing: the canary skipped; the length check
/// skipped; the ¾ bound skipped.
#[test]
fn ntstat_s_answer_is_read_where_it_holds_it() {
    let me = (4242, 502, 77);
    let canary = described(1, &v4([0; 4], 0), me, 280);
    let game = described(2, &v4([0; 4], 34197), (900, 502, 88), 280);
    let six = [
        &[28, 30][..],
        &34197u16.to_be_bytes(),
        &[0; 4],
        &[0; 15],
        &[1],
        &[0; 4],
    ]
    .concat();
    let rogue = described(3, &six, (901, 502, 89), 280);
    let added = stat_message(1, 0, &[]);
    let (ended, room) = (stat_message(2, 0, &[]), 4 << 20);
    let read = |records: &[Vec<u8>]| record::stats(&stats_answer(room, records), me);
    let all = [canary.clone(), game.clone(), rogue].concat();
    let got = read(&[added.clone(), all, ended.clone()]).unwrap();
    assert_eq!(got.len(), 3);
    let game_read = record::Stat {
        srcref: 2,
        local: at("0.0.0.0:34197"),
        pid: 900,
        upid: 88,
        uid: 502,
    };
    assert_eq!(got[1], game_read);
    assert_eq!(got[2].local, at("[::1]:34197"));
    let both = [canary.clone(), game.clone()].concat();
    let none = Err("this Mac's list of UDP sockets didn't end");
    assert_eq!(read(&[added.clone(), both.clone()]), none);
    let refused = stat_message(2, 1, &[0; 8]);
    let said = Err("this Mac refused to list its UDP sockets");
    assert_eq!(read(&[added.clone(), refused]), said);
    let other = Err("this Mac describes a UDP socket in another form");
    let longer = described(2, &v4([0; 4], 34197), (900, 502, 88), 296);
    assert_eq!(
        read(&[[canary.clone(), longer].concat(), ended.clone()]),
        other
    );
    let cut = both[..both.len() - 8].to_vec();
    let past = Err("a message's length runs past its record");
    assert_eq!(read(&[cut, ended.clone()]), past);
    let nowhere = described(2, &[0; 28], (900, 502, 88), 280);
    let unaddressed = Err("this Mac describes a UDP socket's address in another form");
    assert_eq!(
        read(&[[canary.clone(), nowhere].concat(), ended.clone()]),
        unaddressed
    );
    let near = record::stats(&stats_answer(6000, &[both.clone(), ended.clone()]), me);
    assert_eq!(
        near,
        Err("this Mac's list of UDP sockets came near the end of its room")
    );
    let theirs = Err("this Mac's list of UDP sockets doesn't hold svrngs's own");
    assert_eq!(read(&[game.clone(), ended.clone()]), theirs);
    let moved = described(1, &v4([0; 4], 0), (4242, 502, 78), 280);
    assert_eq!(
        read(&[moved, game, ended]),
        theirs,
        "a canary read off by its unique id"
    );
}

/// **A UDP socket is held by the process that last used it while its pid
/// is still that process** (SHARE_BINDING_UDP §4.6 (4)): the unique id of
/// the process at that pid now matched to the socket's; another, or none
/// there, holds nothing, so the share holds. Planted, watched failing: the
/// unique id not compared (a pid used again taken as the socket's user).
#[test]
fn a_udp_socket_is_held_by_its_last_user_while_its_pid_is_that_process() {
    let stat = record::Stat {
        srcref: 2,
        local: at("0.0.0.0:34197"),
        pid: 900,
        upid: 88,
        uid: 502,
    };
    assert_eq!(super::last_user(&stat, Some((1, 55, 88))), Some((900, 55)));
    assert_eq!(
        super::last_user(&stat, Some((1, 55, 89))),
        None,
        "the pid used again"
    );
    assert_eq!(super::last_user(&stat, None), None, "no process there");
}

/// **On a Mac a UDP port is read by ntstat, as it is now, whatever keeps its
/// sockets** (SHARE_BINDING_UDP §4.6): a socket this test binds is read on
/// its port, at its address, held by this process by its pid and start; a
/// program's socket bound beside the approved one, kept only in a message
/// it sent itself and hasn't read, is read too, and holds the share.
#[cfg(target_os = "macos")]
#[test]
fn a_mac_udp_port_is_read_by_ntstat_as_it_is_now() {
    let ours = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let port = ours.local_addr().unwrap().port();
    let (read, took) = super::port(Raw::Udp, port, None).unwrap();
    assert_eq!(took, Took::Datagram);
    let me = (std::process::id(), start(std::process::id()).unwrap());
    let socket = &read.sockets[..];
    assert_eq!(socket.len(), 1, "{read:?}");
    assert_eq!(
        (socket[0].holders.clone(), socket[0].at),
        ([me].into(), [127, 0, 0, 1].into())
    );
    let game = Serving::new("udp", None);
    let approved = approved(Raw::Udp, &game, Some(game.pid())).unwrap();
    let (alone, took) = super::port(Raw::Udp, game.1, None).unwrap();
    assert_eq!(binding::check(Some(&approved), &alone, &took), Ok(()));
    let kept = Serving::new("inflight", Some(game.1));
    let (now, took) = super::port(Raw::Udp, game.1, None).unwrap();
    assert_eq!(now.sockets.len(), 2, "{now:?}");
    let held = binding::check(Some(&approved), &now, &took);
    assert_eq!(held, Err(binding::Held::Another));
    drop(kept);
}

/// `/usr/bin/systemctl --user` with `args`, what it printed.
#[cfg(target_os = "linux")]
fn systemctl(args: &[&str]) -> String {
    let out = std::process::Command::new("/usr/bin/systemctl")
        .arg("--user")
        .args(args)
        .output();
    String::from_utf8_lossy(&out.expect("systemctl runs here").stdout)
        .trim()
        .to_owned()
}

/// What answers on `port` once something listens there, within 10 s, when
/// its sockets aren't `not`.
#[cfg(target_os = "linux")]
fn listening(port: u16, not: &[u64]) -> Answering {
    for _ in 0..100 {
        let read = answering(Raw::Tcp, port, None).unwrap();
        let ids: Vec<u64> = read.read.sockets.iter().map(|s| s.id).collect();
        if !ids.is_empty() && ids.iter().all(|id| !not.contains(id)) {
            return read;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    panic!("nothing new listens on {port}");
}

/// A port nothing listens on now.
#[cfg(target_os = "linux")]
fn free_port() -> u16 {
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    free.local_addr().unwrap().port()
}

/// **On Linux a unit's program is named that unit, granted with its files'
/// hash, and renewed after a kill -9 from its subtree read now**
/// (svrn-docs KEEP_SHARING_ON_RESTART §2): `svrngs-keeper-test-renew`, a
/// user unit under `~/.config` serving `python3 -m http.server`, is shown
/// as the unit with its Description, and its approval grants it; the
/// socket's cgroup id is among the subtree's directory inodes. Killed and
/// started again by systemd, the old approval holds it, and one made from
/// the cgroups read now carries the door's connection. A drop-in added
/// under `~/.config` changes the grant; a transient unit
/// (`systemd-run --unit`), even with a drop-in of the lender's there, is
/// named and never granted; a scope's program is named as a program. Each
/// unit removed after. Run on the host, outside a toolbox, whose user
/// namespace can't read the unit's `/proc/<pid>/fd`. Planted, each watched
/// failing on this Fedora 45 box (systemd 262): a cgroup's id read as
/// anything but its directory's inode, `ino() ^ 1` (the socket's cgroup
/// not in the subtree); the transient check skipped (the transient unit
/// granted by its drop-in).
#[cfg(target_os = "linux")]
#[test]
#[ignore = "run by name by scripts/check.sh: keeper e2e, in the gate image"]
fn a_unit_s_program_is_named_granted_and_renewed_after_it_restarts() {
    use crate::job::{now, Keep};
    let (port, unit) = (free_port(), "svrngs-keeper-test-renew.service");
    let units = format!("{}/.config/systemd/user", std::env::var("HOME").unwrap());
    let (file, drop_in) = (format!("{units}/{unit}"), format!("{units}/{unit}.d"));
    let transient = "svrngs-keeper-test-transient.service";
    let transient_in = format!("{units}/{transient}.d");
    struct Removed(Vec<String>, Vec<String>);
    impl Drop for Removed {
        fn drop(&mut self) {
            for unit in &self.0 {
                systemctl(&["stop", unit]);
            }
            for path in &self.1 {
                let _ = (std::fs::remove_file(path), std::fs::remove_dir_all(path));
            }
            systemctl(&["daemon-reload"]);
        }
    }
    let made = vec![file.clone(), drop_in.clone(), transient_in.clone()];
    let _removed = Removed(vec![unit.into(), transient.into()], made);
    std::fs::create_dir_all(&units).unwrap();
    let serve = format!("/usr/bin/python3 -m http.server {port} --bind 127.0.0.1");
    let body = format!("[Unit]\nDescription=renew, svrngs's test\n[Service]\nExecStart={serve}\nRestart=on-failure\nRestartSec=1\n");
    std::fs::write(&file, body).unwrap();
    systemctl(&["daemon-reload"]);
    systemctl(&["start", unit]);
    let shown = listening(port, &[]);
    let said: Vec<Answer> = shown.shown.iter().map(|(_, a)| a.clone()).collect();
    let description = Some("renew, svrngs's test".into());
    assert_eq!(
        said,
        [Answer::Job {
            unit: unit.into(),
            description
        }]
    );
    let (approved, answers) = crate::share::approve(
        (std::num::NonZeroU16::new(port).unwrap(), Raw::Tcp),
        Ok(shown.clone()),
        None,
        None,
    )
    .unwrap();
    let lend = crate::lend::Lend {
        name: crate::lend::LendName::parse("renew").unwrap(),
        source: crate::lend::Source::Port(std::num::NonZeroU16::new(port).unwrap()),
        kind: crate::lend::Program::parse("k").unwrap(),
        terms: Default::default(),
    };
    let keep = crate::share::kept(&lend, (&approved, &answers)).expect("granted");
    assert_eq!(keep.unit, unit);
    let read = now(unit).unwrap();
    assert_eq!(read.keep, keep);
    let crate::job::Scope::Cgroups(cgroups) = read.scope;
    assert!(
        approved.cgroups.is_subset(&cgroups),
        "{approved:?} in {cgroups:?}",
    );
    let pid = systemctl(&["show", "-p", "MainPID", "--value", unit]);
    assert!(std::process::Command::new("kill")
        .args(["-9", &pid])
        .status()
        .unwrap()
        .success());
    let ids: Vec<u64> = shown.read.sockets.iter().map(|s| s.id).collect();
    listening(port, &ids);
    let dialled = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    let conn = Conn {
        local: dialled.local_addr().unwrap(),
        peer: dialled.peer_addr().unwrap(),
    };
    let (after, took) = super::port(Raw::Tcp, port, Some(conn)).unwrap();
    assert_eq!(
        binding::check(Some(&approved), &after, &took),
        Err(binding::Held::Another)
    );
    let read = now(unit).unwrap();
    assert_eq!(read.keep, keep, "its files unchanged by a restart");
    let crate::job::Scope::Cgroups(cgroups) = read.scope;
    let chosen = binding::Chosen::Cgroups(cgroups);
    let renewed = binding::approve(&after, Some(&chosen)).unwrap();
    assert_eq!(
        binding::check(Some(&renewed), &after, &took),
        Ok(()),
        "renewed"
    );
    std::fs::create_dir_all(&drop_in).unwrap();
    std::fs::write(
        format!("{drop_in}/more.conf"),
        "[Service]\nEnvironment=MORE=1\n",
    )
    .unwrap();
    systemctl(&["daemon-reload"]);
    let changed: Keep = now(unit).unwrap().keep;
    assert_ne!(
        changed.files, keep.files,
        "a drop-in of the lender's changes the grant"
    );
    let other = free_port();
    // A drop-in of the lender's for it, which systemd applies to a
    // transient unit too: only its being transient refuses the grant.
    std::fs::create_dir_all(&transient_in).unwrap();
    std::fs::write(
        format!("{transient_in}/more.conf"),
        "[Service]\nEnvironment=MORE=1\n",
    )
    .unwrap();
    systemctl(&["daemon-reload"]);
    let run_args = [
        "--user",
        "--unit",
        transient,
        "/usr/bin/python3",
        "-m",
        "http.server",
    ];
    let mut run = std::process::Command::new("systemd-run");
    run.args(run_args)
        .args([&other.to_string(), "--bind", "127.0.0.1"]);
    assert!(run.status().unwrap().success());
    let shown = listening(other, &[]);
    let said: Vec<Answer> = shown.shown.iter().map(|(_, a)| a.clone()).collect();
    assert!(
        matches!(&said[..], [Answer::Job { unit, .. }] if unit == transient),
        "{said:?}"
    );
    // Linux reads the grant from what answers alone (share.rs `kept`).
    assert_eq!(
        crate::share::kept(&lend, (&approved, &said)),
        None,
        "a transient unit never granted"
    );
    assert!(now(transient).is_err());
    let scoped = free_port();
    let scope = [
        "--user",
        "--scope",
        "-q",
        "/usr/bin/python3",
        "-m",
        "http.server",
    ];
    let mut scope = std::process::Command::new("systemd-run")
        .args(scope)
        .args([&scoped.to_string(), "--bind", "127.0.0.1"])
        .spawn()
        .unwrap();
    let shown = listening(scoped, &[]);
    let _ = (scope.kill(), scope.wait());
    assert!(
        matches!(&shown.shown[..], [(_, Answer::Program { .. })]),
        "{:?}",
        shown.shown
    );
}

/// **What an approval follows is one program, or one other account, for
/// every socket, else nothing** (lend.rs `Follows`): two sockets held by
/// processes running one file as one account, that program; one holder
/// running another file, or one whose file can't be read, nothing; a socket
/// none of whose holders can be read, the account it is shown as, and none
/// where it is shown as no account, with the service its socket's cgroup
/// lies in, or none; nothing there, nothing. This process
/// itself, read by this system's reader, is its own executable run as this
/// account. Planted, each watched failing: only the first holder compared
/// (`all` skipped: the other file followed); the service left out of
/// another account's (two services of one account followed as one).
#[test]
fn what_an_approval_follows_is_one_program_or_one_account_for_every_socket() {
    let at = std::net::Ipv4Addr::LOCALHOST.into();
    let socket = |id, holders: &[u32]| binding::Socket {
        id,
        cgroup: None,
        holders: holders.iter().map(|&pid| (pid, 1)).collect(),
        at,
        dual: false,
        peer: Peer::Unread,
    };
    let read = |sockets| Read {
        sockets,
        ..Read::default()
    };
    let serve = Follows::Program {
        account: 1000,
        path: "/usr/bin/serve".into(),
        command: "5f1c".into(),
    };
    let program = |pid| match pid {
        1 | 2 => Some(serve.clone()),
        3 => Some(Follows::Program {
            account: 1000,
            path: "/usr/bin/other".into(),
            command: "5f1c".into(),
        }),
        _ => None,
    };
    let held = read(vec![socket(1, &[1]), socket(2, &[2])]);
    assert_eq!(follows(&held, &[], program, unit), Some(serve.clone()));
    let other = read(vec![socket(1, &[1]), socket(2, &[2, 3])]);
    assert_eq!(follows(&other, &[], program, unit), None, "another file");
    let unread = read(vec![socket(1, &[1, 4])]);
    assert_eq!(
        follows(&unread, &[], program, unit),
        None,
        "a holder unread"
    );
    let theirs = |cgroup| {
        let socket = |id| binding::Socket {
            cgroup,
            ..socket(id, &[])
        };
        read(vec![socket(5), socket(6)])
    };
    let shown = ["5", "6"].map(|id| {
        let account = "65534".into();
        (id.parse().unwrap(), Answer::Account { account })
    });
    let unit = |id| (id < 9).then(|| format!("/system.slice/{id}.service"));
    let account = |unit: Option<&str>| {
        let unit = unit.map(str::to_owned);
        Some(Follows::Account {
            account: "65534".into(),
            unit,
        })
    };
    let web = follows(&theirs(Some(7)), &shown, program, unit);
    assert_eq!(web, account(Some("/system.slice/7.service")));
    let mail = follows(&theirs(Some(8)), &shown, program, unit);
    assert_ne!(mail, web, "another service");
    assert_eq!(
        follows(&theirs(Some(9)), &shown, program, unit),
        account(None)
    );
    assert_eq!(follows(&theirs(None), &shown, program, unit), account(None));
    let split = read(vec![
        theirs(Some(7)).sockets[0].clone(),
        theirs(Some(8)).sockets[1].clone(),
    ]);
    assert_eq!(follows(&split, &shown, program, unit), None, "two services");
    let none = follows(&theirs(Some(7)), &[], program, unit);
    assert_eq!(none, None, "shown as no account");
    assert_eq!(
        follows(&read(Vec::new()), &[], program, unit),
        None,
        "nothing"
    );
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        let me = program_of_self();
        let exe = std::env::current_exe().unwrap().canonicalize().unwrap();
        let account = mine().unwrap();
        let argv: Vec<String> = std::env::args().collect();
        let cwd = std::env::current_dir().unwrap();
        let command = command(&argv, &cwd, Path::exists);
        let path = exe;
        assert_eq!(
            me,
            Some(Follows::Program {
                account,
                path,
                command
            })
        );
    }
}

/// **A command line is followed by its arguments, a relative path made
/// absolute against the folder it was started in** (`command`): `node
/// server.js` in /app is `node ./server.js` there and `node /app/server.js`
/// anywhere; `node other.js` is another, and so is `node server.js` in /b,
/// another file; a flag and a word that names no file are kept as they are.
/// A `KERN_PROCARGS2` answer reads back its arguments, none where it is cut
/// short. Planted, each watched failing: the arguments not hashed (`node
/// other.js` taken for `node server.js`); relative paths not resolved (`node
/// ./server.js` another).
#[test]
fn a_command_line_is_followed_by_its_arguments_with_relative_paths_made_absolute() {
    let files = ["/app/server.js", "/app/other.js", "/b/server.js"];
    let exists = |p: &Path| files.iter().any(|f| Path::new(f) == p);
    let line = |cwd: &str, args: &[&str]| {
        let argv: Vec<String> = ["node"].iter().chain(args).map(|a| a.to_string()).collect();
        command(&argv, Path::new(cwd), exists)
    };
    let server = line("/app", &["server.js", "--port", "8080"]);
    assert_eq!(line("/app", &["./server.js", "--port", "8080"]), server);
    assert_eq!(line("/tmp", &["/app/server.js", "--port", "8080"]), server);
    assert_ne!(
        line("/app", &["other.js", "--port", "8080"]),
        server,
        "another script"
    );
    assert_ne!(
        line("/b", &["server.js", "--port", "8080"]),
        server,
        "another file"
    );
    assert_ne!(
        line("/app", &["server.js", "--port", "8081"]),
        server,
        "another flag"
    );
    assert_eq!(
        line("/app", &["serve"]),
        line("/b", &["serve"]),
        "no file named"
    );
    let mut answer = 2u32.to_ne_bytes().to_vec();
    answer.extend(b"/usr/bin/node\0\0\0node\0server.js\0HOME=/app\0");
    let args = |a: &[u8]| record::args(a);
    assert_eq!(args(&answer), Some(vec!["node".into(), "server.js".into()]));
    assert_eq!(args(&answer[..20]), None, "cut short");
}

/// This process as [`program`] reads it, its path made canonical, as
/// `current_exe` is compared.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn program_of_self() -> Option<Follows> {
    match program(std::process::id())? {
        Follows::Program {
            account,
            path,
            command,
        } => Some(Follows::Program {
            account,
            path: path.canonicalize().ok()?,
            command,
        }),
        theirs => Some(theirs),
    }
}
