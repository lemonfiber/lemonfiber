//! An engine that serves an image as a test scripts it.

use std::sync::Mutex;

use async_trait::async_trait;
use lemonfiber_ports::program::Unran;
use lemonfiber_ports::serving::{
    Answering, Asked, Network, Serve, Served, Serving, StandIn, Standing,
};

/// Serves every service the same way, and keeps what it was asked.
pub struct Serves {
    answer: Result<Served, Unran>,
    beside: Option<Result<Served, Unran>>,
    standing: Result<Standing, Unran>,
    log: String,
    checked: String,
    asked: Mutex<Vec<Serve>>,
    mounted: Mutex<Vec<(String, Vec<u8>)>>,
    removed: Mutex<Vec<Served>>,
    stood_in: Mutex<Vec<StandIn>>,
    unanswering: Option<Unran>,
    heard: Vec<Asked>,
    fencing: Fencing,
}

/// What the fences a test's containers are held inside answer, and what they were asked.
#[derive(Default)]
struct Fencing {
    standing: Mutex<Vec<Result<Standing, Unran>>>,
    log: Mutex<Vec<String>>,
    network: Option<Result<Network, Unran>>,
    started: Mutex<usize>,
    fences: Mutex<Vec<Serve>>,
    unfenced: Mutex<Vec<Served>>,
    unnetworked: Mutex<Vec<Network>>,
    unstarted: Option<Unran>,
}

/// What every fence a test holds a container inside is known by, before its place among them.
const FENCE: &str = "fence-";

/// Each file beneath `directory`, at its path beneath `landing`, into `found`.
fn beneath(directory: &std::path::Path, landing: &str, found: &mut Vec<(String, Vec<u8>)>) {
    for entry in std::fs::read_dir(directory).into_iter().flatten().flatten() {
        let at = entry.path();
        let named = format!("{landing}/{}", entry.file_name().to_string_lossy());
        let kind = entry.file_type();
        if kind.as_ref().is_ok_and(std::fs::FileType::is_dir) {
            beneath(&at, &named, found);
        } else if kind.as_ref().is_ok_and(std::fs::FileType::is_file) {
            found.push((named, std::fs::read(&at).unwrap_or_default()));
        }
    }
}

/// A stand-in that answers nothing, standing for one the engine would answer, and says it
/// was asked what a test gave it.
struct Answers(u16, Vec<Asked>);

/// The first port a fixture's stand-in that lets the machine choose its port answers on, the
/// next one after it the next, and so on.
pub const CHOSEN: u16 = 49_400;

impl Answering for Answers {
    fn port(&self) -> u16 {
        self.0
    }

    fn asked(&self) -> Vec<Asked> {
        self.1.clone()
    }
}

impl Serves {
    /// Every service is served as `served`, and stands running with no health check.
    #[must_use]
    pub fn up(served: Served) -> Self {
        Self {
            answer: Ok(served),
            beside: None,
            standing: Ok(Standing::Running),
            log: String::new(),
            checked: String::new(),
            asked: Mutex::new(Vec::new()),
            mounted: Mutex::new(Vec::new()),
            removed: Mutex::new(Vec::new()),
            stood_in: Mutex::new(Vec::new()),
            unanswering: None,
            heard: Vec::new(),
            fencing: Fencing::default(),
        }
    }

    /// Each fence stands as each of `standing` in turn, every one asked of, and as the last
    /// from then on, rather than healthy.
    #[must_use]
    pub fn fences_standing(self, standing: Vec<Result<Standing, Unran>>) -> Self {
        Self {
            fencing: Fencing {
                standing: Mutex::new(standing),
                ..self.fencing
            },
            ..self
        }
    }

    /// Each fence's log reads as each of `log` in turn, every time one is read, and as the
    /// last from then on.
    #[must_use]
    pub fn fences_logging(self, log: &[&str]) -> Self {
        Self {
            fencing: Fencing {
                log: Mutex::new(log.iter().map(|one| (*one).to_owned()).collect()),
                ..self.fencing
            },
            ..self
        }
    }

    /// No fence can be started, for `unran`.
    #[must_use]
    pub fn unfencing(self, unran: Unran) -> Self {
        Self {
            fencing: Fencing {
                unstarted: Some(unran),
                ..self.fencing
            },
            ..self
        }
    }

    /// Every network made is answered as `network`.
    #[must_use]
    pub fn networking(self, network: Result<Network, Unran>) -> Self {
        Self {
            fencing: Fencing {
                network: Some(network),
                ..self.fencing
            },
            ..self
        }
    }

    /// Every fence started, in order.
    #[must_use]
    pub fn fences(&self) -> Vec<Serve> {
        held(&self.fencing.fences)
    }

    /// Every fence taken away, in order.
    #[must_use]
    pub fn unfenced(&self) -> Vec<Served> {
        held(&self.fencing.unfenced)
    }

    /// Every network taken away, in order.
    #[must_use]
    pub fn networks_removed(&self) -> Vec<Network> {
        held(&self.fencing.unnetworked)
    }

    /// Whether `served` is one of the fences started.
    fn fenced(served: &Served) -> bool {
        served.container.starts_with(FENCE)
    }

    /// How `served` stands: a fence as its standings are given in turn, healthy once they
    /// run out; any other container as every one stands.
    fn standing_of(&self, served: &Served) -> Result<Standing, Unran> {
        if Self::fenced(served) {
            return in_turn(&self.fencing.standing).unwrap_or(Ok(Standing::Healthy));
        }
        self.standing.clone()
    }

    /// What `served`'s log reads: a fence's as its logs are given in turn, empty once they
    /// run out; any other container's as every one's reads.
    fn log_of(&self, served: &Served) -> String {
        if Self::fenced(served) {
            return in_turn(&self.fencing.log).unwrap_or_default();
        }
        self.log.clone()
    }

    /// The fence for `serve` started on `network`, or refused where no fence can be.
    fn fenced_on(&self, network: &Network, serve: &Serve) -> Result<Served, Unran> {
        self.fencing
            .unstarted
            .clone()
            .map_or_else(|| Ok(self.fence(network, serve)), Err)
    }

    /// The fence for `serve` started on `network`, kept as asked.
    fn fence(&self, network: &Network, serve: &Serve) -> Served {
        let at = self
            .fencing
            .fences
            .lock()
            .map(|mut held| {
                held.push(serve.clone());
                held.len()
            })
            .unwrap_or_default();
        Served {
            container: format!("{FENCE}{at}"),
            network: network.name.clone(),
            hostname: format!("{FENCE}{at}"),
            addresses: Vec::new(),
            machine: network.machine.clone(),
            port: None,
            contract: None,
        }
    }

    /// Keep `stand_in` as asked, and answer for it with nothing, or refuse it where this
    /// answers no stand-in.
    fn standing_in(&self, stand_in: &StandIn) -> Result<Box<dyn Answering>, Unran> {
        let chosen = self.stood_in.lock().map_or(CHOSEN, |mut held| {
            let chosen = CHOSEN.saturating_add(
                u16::try_from(held.iter().filter(|one| one.port == 0).count()).unwrap_or(u16::MAX),
            );
            held.push(stand_in.clone());
            chosen
        });
        match &self.unanswering {
            Some(unran) => Err(unran.clone()),
            None => Ok(Box::new(Answers(
                Some(stand_in.port)
                    .filter(|port| *port != 0)
                    .unwrap_or(chosen),
                self.heard.clone(),
            ))),
        }
    }

    /// No stand-in can answer, for `unran`.
    #[must_use]
    pub fn unanswering(self, unran: Unran) -> Self {
        Self {
            unanswering: Some(unran),
            ..self
        }
    }

    /// Every stand-in it answers says it was asked `heard`.
    #[must_use]
    pub fn hearing(self, heard: Vec<Asked>) -> Self {
        Self { heard, ..self }
    }

    /// Every stand-in it was asked to answer, in the order asked.
    #[must_use]
    pub fn stood_in(&self) -> Vec<StandIn> {
        self.stood_in
            .lock()
            .map(|held| held.clone())
            .unwrap_or_default()
    }

    /// A container known as a test's, reached on the loopback interface at `port`.
    #[must_use]
    pub fn on(port: u16) -> Self {
        Self::up(Served {
            container: "4f1c2d3e5a6b7c8d9e0f".to_owned(),
            network: "lemonfiber-record-1-1-0".to_owned(),
            hostname: "4f1c2d3e5a6b".to_owned(),
            addresses: vec!["172.18.0.2".to_owned()],
            machine: vec!["recording-host".to_owned()],
            port: Some(port),
            contract: None,
        })
    }

    /// Every service served is reached on the loopback interface at `port` for its
    /// contracts, apart from its own port.
    #[must_use]
    pub fn contracted(self, port: u16) -> Self {
        Self {
            answer: self.answer.map(|served| Served {
                contract: Some(port),
                ..served
            }),
            ..self
        }
    }

    /// No service can be served, because there is no engine in a test.
    #[must_use]
    pub fn unreachable() -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self::refusing(Unran::Unreachable {
            reason: "no engine in a test".to_owned(),
        }))
    }

    /// No service can be served, for `unran`.
    #[must_use]
    pub fn refusing(unran: Unran) -> Self {
        Self {
            answer: Err(unran),
            ..Self::on(0)
        }
    }

    /// A container started beside another is served as `answer` instead.
    #[must_use]
    pub fn besides(self, answer: Result<Served, Unran>) -> Self {
        Self {
            beside: Some(answer),
            ..self
        }
    }

    /// Every container stands as `standing`.
    #[must_use]
    pub fn standing(self, standing: Standing) -> Self {
        Self {
            standing: Ok(standing),
            ..self
        }
    }

    /// The engine will not say how any container stands, for `unran`.
    #[must_use]
    pub fn unstanding(self, unran: Unran) -> Self {
        Self {
            standing: Err(unran),
            ..self
        }
    }

    /// Every container's log reads `log`.
    #[must_use]
    pub fn logging(self, log: &str) -> Self {
        Self {
            log: log.to_owned(),
            ..self
        }
    }

    /// The last run of every container's own health check wrote `checked`.
    #[must_use]
    pub fn checking(self, checked: &str) -> Self {
        Self {
            checked: checked.to_owned(),
            ..self
        }
    }

    /// Every service asked to be served, in order.
    #[must_use]
    pub fn asked(&self) -> Vec<Serve> {
        self.asked
            .lock()
            .map(|held| held.clone())
            .unwrap_or_default()
    }

    /// Every container taken away, in order.
    #[must_use]
    pub fn removed(&self) -> Vec<Served> {
        self.removed
            .lock()
            .map(|held| held.clone())
            .unwrap_or_default()
    }

    /// The one answer, with `serve` kept.
    fn serving(&self, serve: &Serve) -> Result<Served, Unran> {
        self.keeping(serve);
        self.answer.clone()
    }

    /// `serve` kept as asked, with each file it mounts and every file each directory it
    /// mounts holds then.
    fn keeping(&self, serve: &Serve) {
        let _ = self.asked.lock().map(|mut held| held.push(serve.clone()));
        let mut found = Vec::new();
        for bound in &serve.binds {
            if bound.source.is_file() {
                found.push((
                    bound.target.clone(),
                    std::fs::read(&bound.source).unwrap_or_default(),
                ));
            } else {
                beneath(&bound.source, &bound.target, &mut found);
            }
        }
        let _ = self.mounted.lock().map(|mut held| held.extend(found));
    }

    /// Every file a served container was handed through a mount, at the path it lands at
    /// inside the container, with what it held when the container was served.
    #[must_use]
    pub fn mounted(&self) -> Vec<(String, Vec<u8>)> {
        self.mounted
            .lock()
            .map(|held| held.clone())
            .unwrap_or_default()
    }

    /// The answer to a container started beside another, with `serve` kept: the one
    /// answer where it is the first container started inside a fence, and the answer to a
    /// container beside another after it.
    fn answered_beside(&self, beside: &Served, serve: &Serve) -> Result<Served, Unran> {
        let first = Self::fenced(beside)
            && self.fencing.started.lock().is_ok_and(|mut started| {
                *started += 1;
                *started == 1
            });
        match &self.beside {
            Some(answer) if !first => {
                self.keeping(serve);
                answer.clone()
            }
            _ => self.serving(serve),
        }
    }

    /// `served`, kept among those taken away, or among the fences taken away where it is
    /// one.
    fn removing(&self, served: &Served) {
        let removed = if Self::fenced(served) {
            &self.fencing.unfenced
        } else {
            &self.removed
        };
        let _ = removed.lock().map(|mut held| held.push(served.clone()));
    }
}

/// The first of `each` taken from it where more follow it, and the last left otherwise;
/// nothing where it holds none.
fn in_turn<T: Clone>(each: &Mutex<Vec<T>>) -> Option<T> {
    each.lock().ok().and_then(|mut each| {
        if each.len() > 1 {
            Some(each.remove(0))
        } else {
            each.first().cloned()
        }
    })
}

/// What `held` holds now.
fn held<T: Clone>(held: &Mutex<Vec<T>>) -> Vec<T> {
    held.lock().map(|held| held.clone()).unwrap_or_default()
}

#[async_trait]
impl Serving for Serves {
    async fn serve(&self, serve: &Serve) -> Result<Served, Unran> {
        self.serving(serve)
    }

    async fn network(&self) -> Result<Network, Unran> {
        self.fencing.network.clone().unwrap_or_else(|| {
            Ok(Network {
                name: "lemonfiber-record-1-1-0".to_owned(),
                subnet: "172.18.0.0/16".to_owned(),
                gateway: "172.18.0.1".to_owned(),
                machine: vec!["recording-host".to_owned()],
            })
        })
    }

    async fn on(&self, network: &Network, serve: &Serve) -> Result<Served, Unran> {
        self.fenced_on(network, serve)
    }

    async fn network_removed(&self, network: &Network) {
        let _ = self
            .fencing
            .unnetworked
            .lock()
            .map(|mut held| held.push(network.clone()));
    }

    async fn beside(&self, served: &Served, serve: &Serve) -> Result<Served, Unran> {
        self.answered_beside(served, serve)
    }

    async fn standing(&self, served: &Served) -> Result<Standing, Unran> {
        self.standing_of(served)
    }

    async fn log(&self, served: &Served, _lines: usize) -> String {
        self.log_of(served)
    }

    async fn checked(&self, _served: &Served) -> String {
        self.checked.clone()
    }

    async fn removed(&self, served: &Served) {
        self.removing(served);
    }

    async fn stand_in(&self, stand_in: &StandIn) -> Result<Box<dyn Answering>, Unran> {
        self.standing_in(stand_in)
    }
}
