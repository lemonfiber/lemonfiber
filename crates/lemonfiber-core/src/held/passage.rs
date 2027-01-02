//! A passage between what copies a service out of the engine and what writes the archive, which
//! each work on a thread of their own.
//!
//! What is written at one end is read at the other, a few pieces waiting between them. The
//! reading end reaches its end only once the writing end says it is done: a copy that broke off
//! is an error there, and never a shorter archive.

use std::io::{Error, ErrorKind, Read, Result, Write};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};

/// How many pieces wait between the two ends.
const WAITING: usize = 8;

/// How large a piece is.
const PIECE: usize = 64 * 1024;

/// What the end that is written to says once nobody reads the other.
pub const UNREAD: &str = "nobody writes the archive of this copy any more";

/// One step of a passage.
#[derive(Debug)]
enum Step {
    /// More of what is passed.
    Piece(Vec<u8>),
    /// All of it has been passed.
    Done,
}

/// The end that is written to.
#[derive(Debug)]
pub struct Entrance {
    sending: SyncSender<Step>,
    held: Vec<u8>,
}

/// The end that is read from.
#[derive(Debug)]
pub struct Exit {
    arriving: Receiver<Step>,
    piece: Vec<u8>,
    read: usize,
    is_done: bool,
}

/// A passage, as the end written to and the end read from.
#[must_use]
pub fn passage() -> (Entrance, Exit) {
    let (sending, arriving) = sync_channel(WAITING);
    let entrance = Entrance {
        sending,
        held: Vec::with_capacity(PIECE),
    };
    let exit = Exit {
        arriving,
        piece: Vec::new(),
        read: 0,
        is_done: false,
    };
    (entrance, exit)
}

impl Entrance {
    /// Say that all of it has been written, which nothing else does: an entrance that is
    /// dropped without it is a copy that broke off.
    ///
    /// # Errors
    ///
    /// Where nobody reads the other end any more.
    pub fn done(mut self) -> Result<()> {
        self.flush()?;
        self.send(Step::Done)
    }

    /// Hand `step` over, waiting while enough of them wait to be read.
    fn send(&self, step: Step) -> Result<()> {
        self.sending
            .send(step)
            .map_err(|_| Error::new(ErrorKind::BrokenPipe, UNREAD))
    }
}

impl Write for Entrance {
    fn write(&mut self, bytes: &[u8]) -> Result<usize> {
        self.held.extend_from_slice(bytes);
        if self.held.len() >= PIECE {
            self.flush()?;
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> Result<()> {
        if self.held.is_empty() {
            return Ok(());
        }
        let piece = std::mem::replace(&mut self.held, Vec::with_capacity(PIECE));
        self.send(Step::Piece(piece))
    }
}

impl Read for Exit {
    fn read(&mut self, into: &mut [u8]) -> Result<usize> {
        while self.read == self.piece.len() && !self.is_done {
            match self.arriving.recv() {
                Ok(Step::Piece(piece)) => {
                    self.piece = piece;
                    self.read = 0;
                }
                Ok(Step::Done) => self.is_done = true,
                Err(_) => {
                    return Err(Error::new(
                        ErrorKind::UnexpectedEof,
                        "the copy of a service broke off",
                    ));
                }
            }
        }
        let mut left = self.piece.get(self.read..).unwrap_or_default();
        let read = left.read(into)?;
        self.read += read;
        Ok(read)
    }
}

#[cfg(test)]
mod tests;
