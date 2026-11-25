//! The relay in a helper's sandbox (`pms-fetch.exe relay`): the helper's way to the proxy. It listens on 127.0.0.1, which the
//! helper can reach because they share a container, and passes each connection on to a socket the daemon connected to the
//! proxy, and only ever the proxy, and handed over. See pms/src/relay.rs, the daemon's side, for why and how.

use std::collections::HashMap;
use std::io::{BufRead, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::os::windows::io::{AsRawSocket, FromRawSocket};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// sizeof(WSAPROTOCOL_INFOW).
const INFO: usize = 628;

/// How long a socket asked for may take to come.
const PATIENCE: Duration = Duration::from_secs(30);

/// TCP keepalive on both ends of a connection: after a minute of quiet, a probe every 5 s, and the connection's dropped once ten
/// go unanswered. Without it, a connection to a proxy that went away without saying so (the network gone, a machine off) is never
/// noticed, and keeps its two threads and two sockets for as long as the relay runs.
const KEEPALIVE: TcpKeepalive = TcpKeepalive { on: 1, time_ms: 60_000, interval_ms: 5_000 };

#[repr(C)]
struct TcpKeepalive {
    on: u32,
    time_ms: u32,
    interval_ms: u32,
}

/// SIO_KEEPALIVE_VALS.
const SIO_KEEPALIVE_VALS: u32 = 0x9800_0004;

#[link(name = "ws2_32")]
unsafe extern "system" {
    fn WSASocketW(af: i32, kind: i32, protocol: i32, info: *const u8, group: u32, flags: u32) -> usize;
    fn WSAIoctl(socket: usize, code: u32, input: *const u8, input_size: u32, output: *mut u8, output_size: u32, returned: *mut u32, overlapped: *mut u8, routine: *const u8) -> i32;
}

/// The connections waiting for their sockets, by number, each with where to send its socket (None: there's none).
type Waiting = HashMap<u64, Sender<Option<Vec<u8>>>>;

/// The relay itself (`pms-fetch.exe relay`), in a helper's container: listens on 127.0.0.1, and passes each connection on to a
/// socket it's handed. Ends when its stdin does.
pub fn serve() -> Result<(), String> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let out = Arc::new(Mutex::new(std::io::stdout()));
    say(&out, &format!("port {port}"));
    // What comes back, by the connection it's for.
    let waiting: Arc<Mutex<Waiting>> = Arc::default();
    let back = waiting.clone();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            let mut words = line.split(' ');
            let (Some("socket"), Some(id), Some(hex)) = (words.next(), words.next().and_then(|i| i.parse::<u64>().ok()), words.next()) else { continue };
            let info = (hex != "none").then(|| (0..hex.len()).step_by(2).filter_map(|i| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok()).collect::<Vec<u8>>()).filter(|b| b.len() == INFO);
            match back.lock().ok().and_then(|mut w| w.remove(&id)) {
                Some(to) => {
                    if let Err(unwanted) = to.send(info) {
                        close(unwanted.0);
                    }
                }
                // Too late: its connection gave up waiting. The socket's been made ours all the same, and holds a connection to
                // the proxy: taken, and closed.
                None => close(info),
            }
        }
        // Whoever started it has gone: so does it.
        std::process::exit(0);
    });
    for (id, incoming) in (0u64..).zip(listener.incoming()) {
        let Ok(incoming) = incoming else { continue };
        let (to, from) = channel();
        if let Ok(mut w) = waiting.lock() {
            w.insert(id, to);
        }
        say(&out, &format!("socket {id}"));
        let waiting = waiting.clone();
        std::thread::spawn(move || {
            let answer = from.recv_timeout(PATIENCE);
            // Given up on: no longer waited for (one that comes after this is closed as it comes).
            if let Ok(mut w) = waiting.lock() {
                w.remove(&id);
            }
            // One that came in the moment between is still this one's.
            let info = answer.ok().or_else(|| from.try_recv().ok()).flatten();
            let Some(outgoing) = info.as_deref().and_then(taken) else { return };
            pass(incoming, outgoing);
        });
    }
    Ok(())
}

/// The socket a WSAPROTOCOL_INFOW hands over, made ours.
fn taken(info: &[u8]) -> Option<TcpStream> {
    let raw = unsafe { WSASocketW(-1, -1, -1, info.as_ptr(), 0, 0x01) };
    (raw != usize::MAX).then(|| unsafe { TcpStream::from_raw_socket(raw as u64) })
}

/// A socket handed over that nobody wants: made ours, so that it can be closed (dropped), and its connection with it.
fn close(info: Option<Vec<u8>>) {
    drop(info.as_deref().and_then(taken));
}

fn say(out: &Mutex<std::io::Stdout>, line: &str) {
    if let Ok(mut out) = out.lock() {
        let _ = writeln!(out, "{line}");
        let _ = out.flush();
    }
}

fn keepalive(s: &TcpStream) {
    let mut returned = 0u32;
    let input = (&KEEPALIVE as *const TcpKeepalive).cast::<u8>();
    unsafe { WSAIoctl(s.as_raw_socket() as usize, SIO_KEEPALIVE_VALS, input, size_of::<TcpKeepalive>() as u32, std::ptr::null_mut(), 0, &mut returned, std::ptr::null_mut(), std::ptr::null()) };
}

/// Passes bytes both ways between `a` and `b` until either ends. One that ends as it should (its end said it's done) is passed
/// on as that, and the other way goes on; one that breaks (keepalive found it gone, say) takes the whole connection down, both
/// ways, so that neither thread waits for good on a connection that's over.
fn pass(a: TcpStream, b: TcpStream) {
    keepalive(&a);
    keepalive(&b);
    let (Ok(a2), Ok(b2)) = (a.try_clone(), b.try_clone()) else { return };
    let one_way = |mut from: TcpStream, mut to: TcpStream| {
        let mut buffer = [0u8; 16 * 1024];
        loop {
            let broke = match from.read(&mut buffer) {
                Ok(0) => false,
                Err(_) => true,
                Ok(n) => match to.write_all(&buffer[..n]) {
                    Ok(()) => continue,
                    Err(_) => true,
                },
            };
            if broke {
                let _ = from.shutdown(Shutdown::Both);
                let _ = to.shutdown(Shutdown::Both);
            } else {
                let _ = to.shutdown(Shutdown::Write);
            }
            break;
        }
    };
    let there = std::thread::spawn(move || one_way(a, b2));
    one_way(b, a2);
    let _ = there.join();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bytes go both ways; a side that's done is passed on as done while the other way goes on; and a side that breaks takes
    /// the whole connection down, so that the relay's threads end.
    #[test]
    fn a_connection_ends_with_either_side() {
        let pair = || {
            let l = TcpListener::bind("127.0.0.1:0").unwrap();
            let near = TcpStream::connect(l.local_addr().unwrap()).unwrap();
            (near, l.accept().unwrap().0)
        };
        // helper <-> (a | relay | b) <-> proxy
        let (mut helper, a) = pair();
        let (b, mut proxy) = pair();
        let relay = std::thread::spawn(move || pass(a, b));
        helper.write_all(b"hello").unwrap();
        let mut got = [0u8; 5];
        proxy.read_exact(&mut got).unwrap();
        assert_eq!(&got, b"hello");
        // The helper's done saying: the proxy hears that, and can still answer.
        helper.shutdown(Shutdown::Write).unwrap();
        assert_eq!(proxy.read(&mut got).unwrap(), 0);
        proxy.write_all(b"back!").unwrap();
        helper.read_exact(&mut got).unwrap();
        assert_eq!(&got, b"back!");
        // The proxy goes, and the whole thing's over.
        drop(proxy);
        relay.join().unwrap();
        assert_eq!(helper.read(&mut got).unwrap_or(0), 0);

        // One side breaking: a reset (a linger of 0 makes close send one) ends both ways at once, though the helper hasn't
        // finished.
        let (mut helper, a) = pair();
        let (b, proxy) = pair();
        let relay = std::thread::spawn(move || pass(a, b));
        helper.write_all(b"x").unwrap();
        reset(proxy);
        relay.join().unwrap();
        let mut rest = Vec::new();
        let _ = helper.read_to_end(&mut rest);
    }

    /// Closes `s` with a reset, as a connection that broke does.
    fn reset(s: TcpStream) {
        #[link(name = "ws2_32")]
        unsafe extern "system" {
            fn setsockopt(s: usize, level: i32, name: i32, value: *const u8, size: i32) -> i32;
        }
        // SOL_SOCKET, SO_LINGER: on, for 0 seconds.
        let linger = [1u16, 0u16];
        unsafe { setsockopt(s.as_raw_socket() as usize, 0xffff, 0x0080, linger.as_ptr().cast(), 4) };
        drop(s);
    }
}
