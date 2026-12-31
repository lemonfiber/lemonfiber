//! The stack's end: it takes the calls of the one far end that was introduced, and carries
//! over them what the line asks.

pub mod known;
mod places;
pub mod presenting;
mod standing;

use std::io;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use lemonfiber_ports::random::Random;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, oneshot, Mutex, Semaphore};
use tokio_rustls::server::TlsStream;

use self::known::{Book, Calls};
use self::places::Places;
use self::presenting::Presenting;
use self::standing::{Holding, Live, Standing};
use crate::proof::{bound, proved};
use crate::wire::{heard, passed, say, tell, Answer, Hello, Told, ANSWERS, CARRY, LEAVE, YES};
use crate::{is_hexadecimal, Saying};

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

/// How many hexadecimal digits a far end writes what it drew when it started in.
pub(crate) const RUN: usize = 32;

/// A connection of the far end.
type Call = TlsStream<TcpStream>;

/// Who waits for one, with whose it is.
type Waiting = oneshot::Sender<(Call, Live)>;

/// The stack's end.
pub struct Meeting {
    /// What is known of the far end.
    book: Book,
    /// Who waits for a connection, for a connection that waits to take the next of.
    waiting: (mpsc::Sender<Waiting>, Mutex<mpsc::Receiver<Waiting>>),
    /// Which far end is spoken with.
    standing: Arc<Standing>,
    /// What it presents.
    presenting: Presenting,
    /// How often a connection that waits is asked whether the server answers.
    asking: Duration,
}

impl Meeting {
    /// The stack's end, which reads what is offered at `offered`, keeps what it met at `met`,
    /// presents `presenting`, takes the time from `now`, in seconds since the epoch, and what
    /// nobody can guess from `random`, and says what it notes through `saying`.
    ///
    /// # Errors
    ///
    /// Where what it met is there and cannot be read.
    pub fn new(
        files: (PathBuf, PathBuf),
        presenting: Presenting,
        drawn: (known::Now, Arc<dyn Random>),
        saying: Saying,
    ) -> io::Result<Arc<Self>> {
        Self::asking(files, presenting, drawn, (saying, ASKING))
    }

    /// The same, asking a connection that waits whether the server answers every `asking`.
    pub(crate) fn asking(
        files: (PathBuf, PathBuf),
        presenting: Presenting,
        (now, random): (known::Now, Arc<dyn Random>),
        (saying, asking): (Saying, Duration),
    ) -> io::Result<Arc<Self>> {
        let certificate = presenting.certificate.clone();
        let book = Book::open(files, (certificate, random), now, saying)?;
        let (sender, receiver) = mpsc::channel(MOST);
        Ok(Arc::new(Self {
            book,
            waiting: (sender, Mutex::new(receiver)),
            standing: Arc::default(),
            presenting,
            asking,
        }))
    }

    /// Take every call `listener` gets.
    pub async fn called(self: Arc<Self>, listener: TcpListener) {
        let places = Places::default();
        loop {
            let arrived = arrived(listener.accept().await).await;
            let taken =
                arrived.and_then(|(stream, from)| Some((stream, from, places.take(from.ip())?)));
            if let Some((stream, from, place)) = taken {
                let meeting = Arc::clone(&self);
                tokio::spawn(async move {
                    let hearing = meeting.introduced(stream, from.ip().to_canonical());
                    let introduced = tokio::time::timeout(PATIENCE, hearing).await;
                    drop(place);
                    if let Ok(Ok(Some((call, holding)))) = introduced {
                        let _ = meeting.held(call, holding).await;
                    }
                });
            }
        }
    }

    /// Carry what each connection `listener` takes from the line, which asks from `line`, over
    /// one of the far end. A connection from anywhere else is closed.
    pub async fn asked(self: Arc<Self>, listener: TcpListener, line: IpAddr) {
        let places = Arc::new(Semaphore::new(MOST));
        loop {
            let arrived = arrived(listener.accept().await).await;
            let taken = arrived
                .filter(|(_, from)| from.ip().to_canonical() == line)
                .and_then(|(stream, _)| {
                    Some((stream, Arc::clone(&places).try_acquire_owned().ok()?))
                });
            if let Some((stream, place)) = taken {
                let meeting = Arc::clone(&self);
                tokio::spawn(async move {
                    meeting.carried(stream).await;
                    drop(place);
                });
            }
        }
    }

    /// Carry `stream` over the next connection of the far end, for as long as that far end is
    /// the one spoken with.
    async fn carried(&self, stream: TcpStream) {
        let _ = stream.set_nodelay(true);
        let encrypting = self.presenting.encrypting.accept(stream);
        let encrypted = tokio::time::timeout(PATIENCE, encrypting).await;
        let (sender, receiver) = oneshot::channel();
        let given = async {
            self.waiting.0.send(sender).await.ok()?;
            receiver.await.ok()
        };
        if let Ok(Ok(stream)) = encrypted {
            let given = tokio::time::timeout(ANSWERING, given).await;
            if let Ok(Some((call, live))) = given {
                tokio::select! {
                    () = passed(stream, call, IDLE) => {}
                    () = self.standing.ended(&live) => {}
                }
            }
        }
    }

    /// The call `stream` makes from `from`, counted as one that waits, where it is taken.
    async fn introduced(
        &self,
        stream: TcpStream,
        from: IpAddr,
    ) -> io::Result<Option<(Call, Holding)>> {
        stream.set_nodelay(true)?;
        let mut call = self.presenting.encrypting.accept(stream).await?;
        let bound = bound(call.get_ref().1)?;
        let hello: Hello = heard(&mut call).await?;
        if !is_hexadecimal(&hello.run, RUN) || !proved(&hello.key, &hello.proof, &bound) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let (answer, holding) = self.judged(&hello, from);
        say(&mut call, &answer).await?;
        if let Some(holding) = holding {
            return Ok(Some((call, holding)));
        }
        call.shutdown().await?;
        Ok(None)
    }

    /// What the call that says `hello` from `from` is told, and its place among those that
    /// wait where it is taken.
    fn judged(&self, hello: &Hello, from: IpAddr) -> (Answer, Option<Holding>) {
        let live = Live {
            key: known::known_by(&hello.key),
            run: hello.run.clone(),
        };
        let mut waiting = self.standing.still();
        if self.standing.taken(&live, *waiting) {
            self.book.elsewhere(hello, from);
            let told = Told::Elsewhere;
            return (Answer { told, nonce: None }, None);
        }
        let Calls { told, nonce } = self.book.judged(hello, &live.key, from);
        self.standing.only(self.book.key().as_deref());
        let holding = (told == Told::Taken).then(|| self.standing.hold(live, &mut waiting));
        (Answer { told, nonce }, holding)
    }

    /// Who waits next for a connection, having not gone away since.
    async fn next(&self) -> Option<Waiting> {
        let mut waiting = self.waiting.1.lock().await;
        loop {
            let next = waiting.recv().await?;
            if !next.is_closed() {
                return Some(next);
            }
        }
    }

    /// Have `waiting` wait for another connection, and whether there is room for that.
    fn again(&self, waiting: Waiting) -> bool {
        self.waiting.0.try_send(waiting).is_ok()
    }

    /// Hold `call` until somebody waits for it or it ends, asking now and then whether the
    /// server answers.
    async fn held(&self, mut call: Call, holding: Holding) -> io::Result<()> {
        loop {
            let next = tokio::time::timeout(self.asking, self.next());
            let waiting = tokio::select! {
                waiting = next => waiting.ok().flatten(),
                _ = call.read_u8() => return Ok(()),
            };
            let wanted = self.book.wanted();
            self.standing.only(self.book.key().as_deref());
            if !wanted {
                return tell(&mut call, LEAVE).await;
            }
            if !self.standing.is(&holding.live) {
                let _ = waiting.is_some_and(|waiting| self.again(waiting));
                return Ok(());
            }
            if let Some(waiting) = waiting {
                return self.given((call, holding.live.clone()), waiting).await;
            }
            let answers = answered(&mut call, ANSWERS).await?;
            self.book.heard(answers);
        }
    }

    /// Give `call` to who is `waiting`, once the far end reached its server for it, and leave
    /// them waiting for another where this one is gone.
    async fn given(&self, (mut call, live): (Call, Live), waiting: Waiting) -> io::Result<()> {
        match answered(&mut call, CARRY).await {
            Ok(answers) => {
                self.book.heard(answers);
                if answers {
                    let _ = waiting.send((call, live));
                }
                Ok(())
            }
            Err(why) => {
                self.again(waiting);
                Err(why)
            }
        }
    }
}

/// The connection `accepted`, a port resting where it could not be taken.
async fn arrived(accepted: io::Result<(TcpStream, SocketAddr)>) -> Option<(TcpStream, SocketAddr)> {
    if accepted.is_err() {
        tokio::time::sleep(REST).await;
    }
    accepted.ok()
}

/// Whether the far end says yes to `asked` on `call`.
async fn answered(call: &mut Call, asked: u8) -> io::Result<bool> {
    let answering = async {
        tell(call, asked).await?;
        call.read_u8().await
    };
    tokio::time::timeout(ANSWERING, answering)
        .await
        .map_err(io::Error::from)
        .flatten()
        .map(|answer| answer == YES)
}

#[cfg(test)]
mod tests;
