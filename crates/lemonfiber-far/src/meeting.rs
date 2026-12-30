//! The stack's end: it takes the calls of the one far end that was introduced, and carries
//! over them what the line asks.

pub mod known;

use std::io;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, oneshot, watch, Mutex, Semaphore};
use tokio_rustls::server::TlsStream;
use tokio_rustls::TlsAcceptor;

use self::known::{Book, Calls};
use crate::wire::{heard, passed, say, tell, Hello, Told, ANSWERS, CARRY, LEAVE, YES};
use crate::Saying;

/// The most callers heard out at once that are not known yet.
const STRANGERS: usize = 16;

/// The most connections of the line at once.
const MOST: usize = 160;

/// How long a caller may take to agree the encryption and say who it is.
const PATIENCE: Duration = Duration::from_secs(10);

/// How often a connection that waits is asked whether the server answers.
const ASKING: Duration = Duration::from_secs(20);

/// How long the far end may take to answer, and a request to wait for a connection of it.
const ANSWERING: Duration = Duration::from_secs(12);

/// How long a connection that carries a request may carry nothing.
const IDLE: Duration = Duration::from_secs(5 * 60 * 60);

/// How long a port rests where a connection could not be taken.
const REST: Duration = Duration::from_millis(100);

/// A connection of the far end.
type Call = TlsStream<TcpStream>;

/// Who waits for one.
type Waiting = oneshot::Sender<Call>;

/// The stack's end.
pub struct Meeting {
    /// What is known of the far end.
    book: Book,
    /// Who waits for a connection, for a connection that waits to take the next of.
    waiting: (mpsc::Sender<Waiting>, Mutex<mpsc::Receiver<Waiting>>),
    /// The SHA-256 of the one key whose calls are carried.
    key: watch::Sender<Option<String>>,
}

impl Meeting {
    /// The stack's end, which reads what is offered at `offered`, keeps what it met at `met`,
    /// takes the time from `now`, in seconds since the epoch, and says what it notes through
    /// `saying`.
    ///
    /// # Errors
    ///
    /// Where what it met is there and cannot be read.
    pub fn new(
        (offered, met): (PathBuf, PathBuf),
        now: known::Now,
        saying: Saying,
    ) -> io::Result<Arc<Self>> {
        let book = Book::open(offered, met, now, saying)?;
        let (sender, receiver) = mpsc::channel(MOST);
        let key = watch::Sender::new(book.key());
        Ok(Arc::new(Self {
            book,
            waiting: (sender, Mutex::new(receiver)),
            key,
        }))
    }

    /// Take every call `listener` gets, encrypted by `encrypting`.
    pub async fn called(self: Arc<Self>, listener: TcpListener, encrypting: TlsAcceptor) {
        let strangers = Arc::new(Semaphore::new(STRANGERS));
        loop {
            let Ok((stream, from)) = listener.accept().await else {
                tokio::time::sleep(REST).await;
                continue;
            };
            let Ok(place) = Arc::clone(&strangers).try_acquire_owned() else {
                continue;
            };
            let (meeting, encrypting) = (Arc::clone(&self), encrypting.clone());
            tokio::spawn(async move {
                let hearing = meeting.introduced(stream, from, &encrypting);
                let introduced = tokio::time::timeout(PATIENCE, hearing).await;
                drop(place);
                if let Ok(Ok(Some((call, key)))) = introduced {
                    let _ = meeting.held(call, &key).await;
                }
            });
        }
    }

    /// Carry what each connection `listener` takes asks over one of the far end.
    pub async fn asked(self: Arc<Self>, listener: TcpListener) {
        let places = Arc::new(Semaphore::new(MOST));
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                tokio::time::sleep(REST).await;
                continue;
            };
            let Ok(place) = Arc::clone(&places).try_acquire_owned() else {
                continue;
            };
            let meeting = Arc::clone(&self);
            tokio::spawn(async move {
                meeting.carried(stream).await;
                drop(place);
            });
        }
    }

    /// Carry `stream` over the next connection of the far end, for as long as its key is the
    /// one whose calls are carried.
    async fn carried(&self, stream: TcpStream) {
        let mut key = self.key.subscribe();
        let (sender, receiver) = oneshot::channel();
        let given = async {
            self.waiting.0.send(sender).await.ok()?;
            receiver.await.ok()
        };
        let Ok(Some(call)) = tokio::time::timeout(ANSWERING, given).await else {
            return;
        };
        let _ = stream.set_nodelay(true);
        tokio::select! {
            () = passed(stream, call, IDLE) => {}
            _ = key.changed() => {}
        }
    }

    /// The call `stream` makes from `from`, with the SHA-256 of its key, where it is taken.
    async fn introduced(
        &self,
        stream: TcpStream,
        from: SocketAddr,
        encrypting: &TlsAcceptor,
    ) -> io::Result<Option<(Call, String)>> {
        stream.set_nodelay(true)?;
        let mut call = encrypting.accept(stream).await?;
        let hello: Hello = heard(&mut call).await?;
        let Calls { told, key } = self.book.judged(&hello, from.ip().to_canonical());
        self.keyed();
        say(&mut call, &told).await?;
        if told == Told::Taken {
            return Ok(Some((call, key)));
        }
        call.shutdown().await?;
        Ok(None)
    }

    /// Carry the calls of the key the book holds, and of no other.
    fn keyed(&self) {
        let known = self.book.key();
        self.key.send_if_modified(|key| {
            let changed = *key != known;
            *key = known;
            changed
        });
    }

    /// Hold `call` of `key` until somebody waits for it, asking now and then whether the
    /// server answers.
    async fn held(&self, mut call: Call, key: &str) -> io::Result<()> {
        loop {
            let next = async { self.waiting.1.lock().await.recv().await };
            let waiting = tokio::time::timeout(ASKING, next).await;
            if matches!(&waiting, Ok(Some(gone)) if gone.is_closed()) {
                continue;
            }
            self.keyed();
            if !self.book.wanted() {
                return tell(&mut call, LEAVE).await;
            }
            let ours = self.key.borrow().as_deref() == Some(key);
            match waiting {
                Ok(Some(waiting)) if ours => return self.given(call, waiting).await,
                Ok(Some(waiting)) => {
                    let _ = self.waiting.0.try_send(waiting);
                    return Ok(());
                }
                Ok(None) => return Ok(()),
                Err(_) if ours => {
                    let answers = answered(&mut call, ANSWERS).await?;
                    self.book.heard(answers);
                }
                Err(_) => return Ok(()),
            }
        }
    }

    /// Give `call` to who is `waiting`, once the far end reached its server for it, and leave
    /// them waiting for another where this one is gone.
    async fn given(&self, mut call: Call, waiting: Waiting) -> io::Result<()> {
        match answered(&mut call, CARRY).await {
            Ok(answers) => {
                self.book.heard(answers);
                if answers {
                    let _ = waiting.send(call);
                }
                Ok(())
            }
            Err(why) => {
                let _ = self.waiting.0.try_send(waiting);
                Err(why)
            }
        }
    }
}

/// Whether the far end says yes to `asked` on `call`.
async fn answered(call: &mut Call, asked: u8) -> io::Result<bool> {
    let answering = async {
        tell(call, asked).await?;
        call.read_u8().await
    };
    tokio::time::timeout(ANSWERING, answering)
        .await
        .unwrap_or_else(|_| Err(io::ErrorKind::TimedOut.into()))
        .map(|answer| answer == YES)
}

#[cfg(test)]
mod tests;
