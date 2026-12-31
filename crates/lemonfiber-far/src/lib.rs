//! Both ends of the connection a program beside a media server on another machine calls the
//! stack with and holds open, encrypted, to have requests carried to that one server.
//!
//! The program, the far end, listens on no port. It calls the stack, holds connections open
//! there, and opens one to the one server it was joined to for each the stack asks it to.
//! What it can be told over them is to do that, to say whether the server answers, and to
//! throw its key away; no address, no command and no other version. It carries only what
//! begins as a request does.
//!
//! The key never leaves it: the far end proves on each connection that it holds it. Both
//! ends make a short number of that key, the stack's certificate, the secret of the command
//! and what the stack drew once it had taken the key, which the operator types where lemonfiber
//! asks for it.

pub mod calling;
pub mod code;
mod head;
pub mod kept;
pub mod meeting;
mod proof;
pub mod wire;

/// What says one line in a log.
pub type Saying = std::sync::Arc<dyn Fn(&str) + Send + Sync>;

/// `bytes` in lower-case hexadecimal.
fn hexadecimal(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut written, byte| {
        let _ = write!(written, "{byte:02x}");
        written
    })
}

/// The bytes `text` writes in hexadecimal, where it does.
fn bytes_of(text: &str) -> Option<Vec<u8>> {
    if !is_hexadecimal(text, text.len()) {
        return None;
    }
    text.as_bytes()
        .chunks(2)
        .map(|pair| {
            let pair = std::str::from_utf8(pair).ok().filter(|it| it.len() == 2)?;
            u8::from_str_radix(pair, 16).ok()
        })
        .collect()
}

/// Whether `text` is `digits` lower-case hexadecimal digits.
fn is_hexadecimal(text: &str, digits: usize) -> bool {
    text.len() == digits
        && text
            .bytes()
            .all(|digit| digit.is_ascii_digit() || (b'a'..=b'f').contains(&digit))
}

#[cfg(test)]
pub(crate) mod tests;
