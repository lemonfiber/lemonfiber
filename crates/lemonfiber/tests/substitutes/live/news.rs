//! A Usenet provider an arm stands up: an NNTP server holding the articles of the files a
//! release is made of, each posted whole in one yEnc article, answering the exchange a
//! download client holds with it (the greeting, `AUTHINFO USER` and `AUTHINFO PASS`,
//! `BODY` for each article, and `QUIT`), and the NZB that names those articles.

use std::fmt::Write as _;
use std::io::{BufRead as _, BufReader, Write as _};
use std::net::{IpAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex, PoisonError};

/// The account a download client signs in with.
pub const USER: &str = "lemonfiber-arm";

/// The account's password.
pub const PASSWORD: &str = "lemonfiber-arm-news";

/// The group every article is posted to.
const GROUP: &str = "alt.binaries.lemonfiber";

/// The host every article's id names.
const POSTED_AT: &str = "news.lemonfiber.invalid";

/// The longest line of an article's encoded body, as yEnc posters write it.
const LINE: usize = 128;

/// The offset yEnc adds to every byte.
const SHIFTED: u8 = 42;

/// The byte yEnc escapes a critical byte behind.
const ESCAPE: u8 = b'=';

/// The offset yEnc adds to an escaped byte.
const ESCAPED: u8 = 64;

/// The bytes yEnc never writes as themselves: NUL, LF, CR and its escape.
const CRITICAL: [u8; 4] = [0, b'\n', b'\r', ESCAPE];

/// The polynomial of the CRC-32 yEnc writes, reflected.
const CRC32: u32 = 0xEDB8_8320;

/// One file a release is made of.
#[derive(Debug, Clone)]
pub struct Posted {
    /// Its name, as the poster named it.
    pub name: String,
    /// Its bytes.
    pub bytes: Vec<u8>,
}

/// One article the server holds: its id, and its body as the server sends it.
struct Article {
    id: String,
    lines: Vec<Vec<u8>>,
}

/// The server, listening.
pub struct News {
    /// The address it answers on.
    pub host: IpAddr,
    /// The port it answers on.
    pub port: u16,
    /// The NZB naming every article it holds, for the release titled as it was posted.
    pub nzb: String,
    /// The id of each article a client fetched.
    fetched: Arc<Mutex<Vec<String>>>,
}

impl News {
    /// The server holding `files`, the release titled `title`, answering on `host` alone.
    ///
    /// # Panics
    ///
    /// Where no port can be bound on `host`.
    #[must_use]
    pub fn serving(host: IpAddr, title: &str, files: &[Posted]) -> Option<Self> {
        let listener = TcpListener::bind((host, 0));
        assert!(listener.is_ok(), "{host}: {listener:?}");
        let listener = listener.ok()?;
        let port = listener.local_addr().ok()?.port();
        let articles: Arc<Vec<Article>> = Arc::new(
            files
                .iter()
                .enumerate()
                .map(|(at, file)| Article {
                    id: format!("{}-{at}@{POSTED_AT}", title.replace(' ', ".")),
                    lines: encoded(file),
                })
                .collect(),
        );
        let nzb = nzb(title, files, &articles);
        let fetched = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&fetched);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let articles = Arc::clone(&articles);
                let kept = Arc::clone(&kept);
                std::thread::spawn(move || answer(stream, &articles, &kept));
            }
        });
        Some(Self {
            host,
            port,
            nzb,
            fetched,
        })
    }

    /// How many articles a client fetched.
    #[must_use]
    pub fn fetched(&self) -> usize {
        self.fetched
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }
}

/// Hold one connection on `stream`: greet, take the login, and send each article asked
/// for once the login is taken.
fn answer(stream: TcpStream, articles: &[Article], fetched: &Mutex<Vec<String>>) {
    let Ok(reading) = stream.try_clone() else {
        return;
    };
    let mut writing = stream;
    if writing
        .write_all(b"200 lemonfiber arm news server ready\r\n")
        .is_err()
    {
        return;
    }
    let mut user = false;
    let mut signed_in = false;
    for line in BufReader::new(reading).lines() {
        let Ok(line) = line else {
            return;
        };
        let mut words = line.split_whitespace();
        let command = words.next().unwrap_or_default().to_ascii_uppercase();
        let argument = words.collect::<Vec<_>>();
        let reply: Vec<u8> = match (command.as_str(), argument.as_slice()) {
            ("AUTHINFO", [kind, name]) if kind.eq_ignore_ascii_case("USER") => {
                user = *name == USER;
                b"381 password required".to_vec()
            }
            ("AUTHINFO", [kind, password]) if kind.eq_ignore_ascii_case("PASS") => {
                signed_in = user && *password == PASSWORD;
                if signed_in {
                    b"281 authentication accepted".to_vec()
                } else {
                    b"481 authentication rejected".to_vec()
                }
            }
            ("BODY", _) if !signed_in => b"480 authentication required".to_vec(),
            ("BODY", [id]) => {
                let id = id.trim_start_matches('<').trim_end_matches('>');
                match articles.iter().find(|article| article.id == id) {
                    Some(article) => {
                        fetched
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .push(id.to_owned());
                        body(id, &article.lines)
                    }
                    None => b"430 no such article".to_vec(),
                }
            }
            ("QUIT", _) => {
                let _ = writing.write_all(b"205 closing\r\n");
                return;
            }
            _ => b"500 command not recognised".to_vec(),
        };
        if writing.write_all(&reply).is_err() || writing.write_all(b"\r\n").is_err() {
            return;
        }
    }
}

/// The answer to `BODY` for the article `id` holding `lines`: its status, each line with a
/// leading dot doubled, and the lone dot that ends it.
fn body(id: &str, lines: &[Vec<u8>]) -> Vec<u8> {
    let mut sent = format!("222 0 <{id}>\r\n").into_bytes();
    for one in lines {
        if one.first() == Some(&b'.') {
            sent.push(b'.');
        }
        sent.extend_from_slice(one);
        sent.extend_from_slice(b"\r\n");
    }
    sent.push(b'.');
    sent
}

/// `file` posted whole in one article: its `=ybegin` line, its bytes encoded in lines of
/// [`LINE`], and its `=yend` line naming its size and CRC-32.
fn encoded(file: &Posted) -> Vec<Vec<u8>> {
    let mut lines = vec![
        format!(
            "=ybegin line={LINE} size={} name={}",
            file.bytes.len(),
            file.name
        )
        .into_bytes(),
    ];
    let mut line = Vec::with_capacity(LINE + 1);
    for byte in &file.bytes {
        let shifted = byte.wrapping_add(SHIFTED);
        if CRITICAL.contains(&shifted) {
            line.extend([ESCAPE, shifted.wrapping_add(ESCAPED)]);
        } else {
            line.push(shifted);
        }
        if line.len() >= LINE {
            lines.push(std::mem::take(&mut line));
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines.push(
        format!(
            "=yend size={} crc32={:08x}",
            file.bytes.len(),
            crc32(&file.bytes)
        )
        .into_bytes(),
    );
    lines
}

/// The CRC-32 of `bytes`, as yEnc writes it.
fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(u32::MAX, |crc, byte| {
        (0..8).fold(crc ^ u32::from(*byte), |crc, _| {
            if crc & 1 == 1 {
                (crc >> 1) ^ CRC32
            } else {
                crc >> 1
            }
        })
    })
}

/// The NZB naming each of `articles`, one file of `files` in each, for the release
/// `title`.
fn nzb(title: &str, files: &[Posted], articles: &[Article]) -> String {
    let each = files.iter().zip(articles).enumerate().fold(
        String::new(),
        |mut held, (at, (file, article))| {
            let bytes: usize = article.lines.iter().map(|line| line.len() + 2).sum();
            let _ = write!(
                held,
                "<file poster=\"arm@{POSTED_AT}\" date=\"1793491200\" \
                 subject=\"{title} [{number}/{count}] &quot;{name}&quot; yEnc (1/1)\">\
                 <groups><group>{GROUP}</group></groups>\
                 <segments><segment bytes=\"{bytes}\" number=\"1\">{id}</segment></segments>\
                 </file>",
                title = escaped(title),
                number = at + 1,
                count = files.len(),
                name = escaped(&file.name),
                id = article.id,
            );
            held
        },
    );
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
         <nzb xmlns=\"http://www.newzbin.com/DTD/2003/nzb\">{each}</nzb>"
    )
}

/// `text` written as XML takes it inside an attribute.
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[test]
fn a_file_is_encoded_as_yenc_and_its_crc_is_the_standard_one() {
    assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    let file = Posted {
        name: "one.flac".to_owned(),
        bytes: vec![0, 214, 224, 227, 19, 1],
    };
    let lines = encoded(&file);
    assert_eq!(
        lines.first().map(Vec::as_slice),
        Some(b"=ybegin line=128 size=6 name=one.flac".as_slice())
    );
    assert_eq!(
        lines.get(1).map(Vec::as_slice),
        Some([42, ESCAPE, 64, ESCAPE, 74, ESCAPE, 77, ESCAPE, 125, 43].as_slice())
    );
}

#[test]
fn an_article_line_opening_with_a_dot_is_sent_with_it_doubled() {
    assert_eq!(
        body("one@here", &[b".x".to_vec(), b"y".to_vec()]),
        b"222 0 <one@here>\r\n..x\r\ny\r\n.".to_vec()
    );
}
