//! The resolver of the machine an arm runs on, played by the arm: every name it is asked beneath
//! [`BENEATH`] is written down and answered, and every other is asked on where the machine asked
//! before. It answers on loopback, where the container engine asks what its containers ask it,
//! and at this machine's own address, where a container can ask it directly.

use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::process::Command;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// What every name an arm asks to be seen ends with.
pub(super) const BENEATH: &str = "asked.test";

/// The address each such name is answered with, one set aside for documentation.
pub(super) const ANSWERED: Ipv4Addr = Ipv4Addr::new(203, 0, 113, 9);

/// The port names are asked at.
const PORT: u16 = 53;

/// Where the machine lists the resolvers it asks itself.
const UPSTREAM: &str = "/run/systemd/resolve/resolv.conf";

/// How long one of those is given to answer.
const WITHIN: Duration = Duration::from_secs(3);

/// The most one question or answer holds.
const MOST: usize = 4096;

/// Has the machine, and the engine started again, ask the arm.
const TAKEN: &str = "sysctl -qw net.ipv4.ip_unprivileged_port_start=53
mv /etc/resolv.conf /etc/resolv.conf.before
echo 'nameserver 127.0.0.1' > /etc/resolv.conf";

/// Has the machine ask as it did.
const GIVEN_BACK: &str = "mv /etc/resolv.conf.before /etc/resolv.conf";

/// The names asked so far beneath [`BENEATH`].
type Names = Arc<Mutex<Vec<String>>>;

/// The arm's resolver, put in the place of the machine's until it is dropped.
pub(super) struct Resolver {
    /// The names it was asked.
    seen: Names,
}

/// `script` run as root.
///
/// # Errors
///
/// What it said, where it did not succeed.
fn root(script: &str) -> Result<(), String> {
    let ran = Command::new("sudo")
        .args(["-n", "sh", "-ec", script])
        .output()
        .map_err(|why| why.to_string())?;
    if ran.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&ran.stderr).into_owned())
    }
}

/// The name `question` asks for, and where its question ends.
fn asked(question: &[u8]) -> Option<(String, usize)> {
    let (mut at, mut words) = (12, Vec::new());
    loop {
        let long = usize::from(*question.get(at)?);
        at += 1;
        if long == 0 {
            return Some((words.join("."), at + 4));
        }
        words.push(String::from_utf8_lossy(question.get(at..at + long)?).to_lowercase());
        at += long;
    }
}

/// The answer to `question`, which ends at `end`: [`ANSWERED`] where it asks for an IPv4
/// address, and that there is none otherwise.
fn answering(question: &[u8], end: usize) -> Option<Vec<u8>> {
    let four = question.get(end - 4..end - 2)? == [0, 1];
    let mut answer = question.get(..2)?.to_vec();
    answer.extend([0x81, 0x80, 0, 1, 0, u8::from(four), 0, 0, 0, 0]);
    answer.extend(question.get(12..end)?);
    if four {
        answer.extend([0xc0, 0x0c, 0, 1, 0, 1, 0, 0, 0, 0, 0, 4]);
        answer.extend(ANSWERED.octets());
    }
    Some(answer)
}

/// What `upstream` answers `question`.
fn passed_on(question: &[u8], upstream: SocketAddr) -> Option<Vec<u8>> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.set_read_timeout(Some(WITHIN)).ok()?;
    socket.send_to(question, upstream).ok()?;
    let mut answer = vec![0; MOST];
    let (long, _) = socket.recv_from(&mut answer).ok()?;
    answer.truncate(long);
    Some(answer)
}

/// Answer what `socket` is asked for as long as the arm runs.
fn answered(socket: &Arc<UdpSocket>, upstream: SocketAddr, seen: &Names) {
    let mut held = vec![0; MOST];
    while let Ok((long, who)) = socket.recv_from(&mut held) {
        let question = held.get(..long).unwrap_or_default().to_vec();
        let (socket, seen) = (Arc::clone(socket), Arc::clone(seen));
        std::thread::spawn(move || {
            let answer = match asked(&question) {
                Some((name, end)) if name.ends_with(BENEATH) => {
                    seen.lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .push(name);
                    answering(&question, end)
                }
                _ => passed_on(&question, upstream),
            };
            answer.map(|answer| socket.send_to(&answer, who))
        });
    }
}

/// The first resolver the machine asks itself.
///
/// # Errors
///
/// Where it lists none.
fn upstream() -> Result<SocketAddr, String> {
    let listed = std::fs::read_to_string(UPSTREAM).map_err(|why| format!("{UPSTREAM}: {why}"))?;
    listed
        .lines()
        .filter_map(|line| {
            line.strip_prefix("nameserver ")?
                .trim()
                .parse::<IpAddr>()
                .ok()
        })
        .map(|address| SocketAddr::new(address, PORT))
        .next()
        .ok_or_else(|| format!("{UPSTREAM} names no resolver"))
}

impl Resolver {
    /// Take the place of the machine's resolver, answering at `outward` too, and start the
    /// engine again so it asks here.
    ///
    /// # Errors
    ///
    /// The first step that did not succeed.
    pub(super) fn listening(outward: &str) -> Result<Self, String> {
        let upstream = upstream()?;
        root(TAKEN)?;
        let resolver = Self {
            seen: Names::default(),
        };
        for at in ["127.0.0.1", outward] {
            let socket =
                UdpSocket::bind((at, PORT)).map_err(|why| format!("{at}:{PORT}: {why}"))?;
            let (socket, seen) = (Arc::new(socket), Arc::clone(&resolver.seen));
            std::thread::spawn(move || answered(&socket, upstream, &seen));
        }
        root("systemctl restart docker")?;
        Ok(resolver)
    }

    /// How many names holding `word` it was asked.
    pub(super) fn seen(&self, word: &str) -> usize {
        self.seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|name| name.contains(word))
            .count()
    }
}

impl Drop for Resolver {
    fn drop(&mut self) {
        let _ = root(GIVEN_BACK);
    }
}

#[test]
fn a_question_is_read_and_answered_as_it_was_asked() {
    let mut question = vec![7, 9, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    question.extend(b"\x02N1\x05asked\x04test\x00\x00\x01\x00\x01");

    let read = asked(&question);

    assert_eq!(read, Some(("n1.asked.test".to_owned(), question.len())));
    let answer = answering(&question, question.len()).unwrap_or_default();
    assert!(answer.starts_with(&[7, 9, 0x81, 0x80, 0, 1, 0, 1]));
    assert!(answer.ends_with(&ANSWERED.octets()));
    question.truncate(20);
    assert_eq!(asked(&question), None);
}
