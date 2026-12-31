//! Asking a service on this machine over plain HTTP, as the operator's own tools would.

use std::io::{Read as _, Write as _};
use std::net::TcpStream;
use std::time::Duration;

/// How long one call may take.
const PATIENCE: Duration = Duration::from_secs(60);

/// The address a service on this machine alone answers at.
const LOOPBACK: &str = "127.0.0.1";

/// What a service answered: its status and its body.
#[derive(Debug)]
pub struct Answered {
    /// The status code.
    pub status: u16,
    /// The body, as text.
    pub body: String,
}

/// `method` on `path` of the service on loopback at `port`, presenting `key` as an API
/// key and sending `body` as JSON where there is one.
///
/// # Errors
///
/// Where the service cannot be reached or answers nothing HTTP.
pub fn call(
    method: &str,
    port: u16,
    path: &str,
    key: &str,
    body: Option<&str>,
) -> Result<Answered, String> {
    call_within(method, port, path, key, body, PATIENCE)
}

/// [`call`], waiting up to `patience` for the answer.
///
/// # Errors
///
/// Where the service cannot be reached or answers nothing HTTP within `patience`.
pub fn call_within(
    method: &str,
    port: u16,
    path: &str,
    key: &str,
    body: Option<&str>,
    patience: Duration,
) -> Result<Answered, String> {
    sent(
        method,
        port,
        path,
        &format!("X-Api-Key: {key}"),
        body,
        patience,
    )
}

/// `method` on `path` of the service on loopback at `port`, signed in as the account
/// `name` with `password` over HTTP basic authentication, and sending `body` as JSON
/// where there is one.
///
/// # Errors
///
/// Where the service cannot be reached or answers nothing HTTP.
pub fn call_as(
    method: &str,
    port: u16,
    path: &str,
    (name, password): (&str, &str),
    body: Option<&str>,
) -> Result<Answered, String> {
    use base64::Engine as _;
    let account = base64::engine::general_purpose::STANDARD.encode(format!("{name}:{password}"));
    sent(
        method,
        port,
        path,
        &format!("Authorization: Basic {account}"),
        body,
        PATIENCE,
    )
}

/// `method` on `path` of the service on loopback at `port`, signed in with the session
/// `cookie` its sign-in handed out, and sending `body` as JSON where there is one.
///
/// # Errors
///
/// Where the service cannot be reached or answers nothing HTTP.
pub fn call_signed_in(
    method: &str,
    port: u16,
    path: &str,
    cookie: &str,
    body: Option<&str>,
) -> Result<Answered, String> {
    sent(
        method,
        port,
        path,
        &format!("Cookie: {cookie}"),
        body,
        PATIENCE,
    )
}

/// The session cookie the service on loopback at `port` hands out once `form` is posted to
/// `path` and it answers with a redirect, as its web interface signs a browser in.
///
/// # Errors
///
/// Where the service cannot be reached, answers anything but a redirect, or hands out no
/// cookie.
pub fn signed_in(port: u16, path: &str, form: &str) -> Result<String, String> {
    let (head, _) = exchanged(
        (LOOPBACK, port),
        ("POST", path),
        "Content-Type: application/x-www-form-urlencoded",
        form,
        PATIENCE,
    )?;
    let status = status_of(&head);
    if status / 100 != 3 {
        return Err(format!("POST {path}: {status}"));
    }
    head.lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("set-cookie"))
        .and_then(|(_, value)| value.split(';').next())
        .map(|cookie| cookie.trim().to_owned())
        .ok_or_else(|| format!("POST {path}: no cookie handed out"))
}

/// `method` on `path` of the service on loopback at `port`, presenting `presented` as a
/// header, waiting up to `patience` for the answer.
fn sent(
    method: &str,
    port: u16,
    path: &str,
    presented: &str,
    body: Option<&str>,
    patience: Duration,
) -> Result<Answered, String> {
    let (head, body) = exchanged(
        (LOOPBACK, port),
        (method, path),
        &format!("{presented}\r\nContent-Type: application/json"),
        body.unwrap_or_default(),
        patience,
    )?;
    Ok(Answered {
        status: status_of(&head),
        body,
    })
}

/// `method` on `path` of the service at `at`, an address of this machine and a port,
/// presenting `headers`, each ending its line, and sending `body` as JSON.
///
/// # Errors
///
/// Where the service cannot be reached or answers nothing HTTP.
pub fn call_at(
    at: (&str, u16),
    asking: (&str, &str),
    headers: &str,
    body: &str,
) -> Result<Answered, String> {
    let headers = format!("{headers}Content-Type: application/json");
    let (head, body) = exchanged(at, asking, &headers, body, PATIENCE)?;
    Ok(Answered {
        status: status_of(&head),
        body,
    })
}

/// `method` on `path` of the service at `address` and `port`, with `headers` and `sent`,
/// waiting up to `patience`: the head it answered and its body, unchunked.
fn exchanged(
    (address, port): (&str, u16),
    (method, path): (&str, &str),
    headers: &str,
    sent: &str,
    patience: Duration,
) -> Result<(String, String), String> {
    let mut stream =
        TcpStream::connect((address, port)).map_err(|why| format!("{address}:{port}: {why}"))?;
    let _ = stream.set_read_timeout(Some(patience));
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: {address}:{port}\r\n{headers}\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{sent}",
        sent.len()
    )
    .map_err(|why| format!("{method} {path}: {why}"))?;
    let mut answer = String::new();
    stream
        .read_to_string(&mut answer)
        .map_err(|why| format!("{method} {path}: {why}"))?;
    let (head, rest) = answer.split_once("\r\n\r\n").unwrap_or((&answer, ""));
    if status_of(head) == 0 {
        return Err(format!("{method} {path}: no status in {head}"));
    }
    let chunked = head.lines().any(|line| {
        line.to_ascii_lowercase()
            .starts_with("transfer-encoding: chunked")
    });
    let body = if chunked {
        unchunked(rest)
    } else {
        rest.to_owned()
    };
    Ok((head.to_owned(), body))
}

/// The status code `head` starts with, or 0 where it names none.
fn status_of(head: &str) -> u16 {
    head.split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .unwrap_or_default()
}

/// A chunked body, its chunks joined.
fn unchunked(mut rest: &str) -> String {
    let mut body = String::new();
    while let Some((size, after)) = rest.split_once("\r\n") {
        let Ok(size) = usize::from_str_radix(size.trim(), 16) else {
            break;
        };
        if size == 0 || after.len() < size {
            break;
        }
        body.push_str(&after[..size]);
        rest = after[size..].trim_start_matches("\r\n");
    }
    body
}

/// The status curl is answered as `config` has it ask, handed over on its standard input so
/// nothing of it stands in the arguments, taking whatever certificate is shown.
///
/// # Errors
///
/// Where curl cannot be run or is answered nothing.
pub(super) fn status_over_tls(config: &str) -> Result<u16, String> {
    let mut curl = std::process::Command::new("curl")
        .args(["--insecure", "--silent", "--output", "/dev/null"])
        .args([
            "--max-time",
            "60",
            "--write-out",
            "%{http_code}",
            "--config",
            "-",
        ])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .map_err(|why| why.to_string())?;
    if let Some(mut asking) = curl.stdin.take() {
        asking
            .write_all(config.as_bytes())
            .map_err(|why| why.to_string())?;
    }
    let ended = curl.wait_with_output().map_err(|why| why.to_string())?;
    let said = String::from_utf8_lossy(&ended.stdout).into_owned();
    said.trim()
        .parse()
        .ok()
        .filter(|status| *status != 0)
        .ok_or_else(|| format!("curl ended with {}", ended.status))
}
