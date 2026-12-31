//! What a connection the far end carries has to begin with: the head of one request.

use std::io;

use tokio::io::{AsyncRead, AsyncReadExt as _};

/// The most bytes a head may take.
pub(crate) const LONGEST: usize = 16 * 1024;

/// The most fields a head may hold.
const FIELDS: usize = 100;

/// What ends a head.
const END: &[u8] = b"\r\n\r\n";

/// Everything read from `stream` until a head ended, where it begins with one request for a
/// path.
///
/// # Errors
///
/// Where it begins with anything else, or ends before.
pub(crate) async fn read(stream: &mut (dyn AsyncRead + Send + Unpin)) -> io::Result<Vec<u8>> {
    let mut read = Vec::new();
    let mut chunk = [0_u8; 4096];
    loop {
        let count = stream.read(&mut chunk).await?;
        if count == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        let from = read.len().saturating_sub(END.len() - 1);
        read.extend_from_slice(chunk.get(..count).unwrap_or_default());
        let added = read.get(from..).unwrap_or_default();
        let found = added.windows(END.len()).position(|window| window == END);
        let end = found.map_or(read.len(), |at| from + at + END.len());
        let ended = found.is_some();
        if end > LONGEST || (ended && !asks(read.get(..end).unwrap_or_default())) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        if ended {
            return Ok(read);
        }
    }
}

/// Whether `head` asks for a path, in HTTP/1.1.
fn asks(head: &[u8]) -> bool {
    let mut fields = [httparse::EMPTY_HEADER; FIELDS];
    let mut request = httparse::Request::new(&mut fields);
    request.parse(head).is_ok_and(|parsed| parsed.is_complete())
        && request.version == Some(1)
        && request.method != Some("CONNECT")
        && request.path.is_some_and(|path| path.starts_with('/'))
}

#[cfg(test)]
mod tests;
