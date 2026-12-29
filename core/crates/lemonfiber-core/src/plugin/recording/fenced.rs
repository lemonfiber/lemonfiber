//! Every container a recording serves, held inside a fence on the run's one network, as
//! the stack holds a service inside it: each fence answers questions only for the names of
//! the run's own containers, lets nothing out of that network but the stand-ins the run
//! answers, and reports each question and connection it refuses. A container that runs
//! inside another's network namespace runs inside that one's fence. Whatever a fence
//! refused fails the service at the step it was refused in, so no recording holds what a
//! host outside the recording answered.

use std::collections::BTreeMap;
use std::sync::Mutex;

use crate::fence::asking::{asked, probed, Engine, REPORTING};
use crate::fence::{Answered, Pass};
use crate::plugin::program::MEBIBYTE;
use crate::plugin::standing_in::Stood;
use crate::ports::serving::{Network, Serve, Served, Serving, Standing};
use crate::project::entry::{DROPPED, PROCESSES, SECURITY};

use super::discovering::{dropped, Discovering};
use super::reached::{Reached, REACHED};
use super::scrubbed::Scrub;
use super::served::{until, Awaited};
use super::Recorder;

/// The step a service fails at where no fence can hold its recording.
pub(super) const FENCE: &str = "fence";

/// The step a service fails at where the engine will not make the run's network.
const NETWORK: &str = "network";

/// How many of the last lines a fence wrote are read for what it refused.
const FENCE_LINES: usize = 10_000;

/// A fence saying it holds its rules.
const HOLDING: Awaited = Awaited {
    passed: "it said it holds its rules",
    unpassed: "it did not say it holds its rules",
};

/// What a fence whose health check has not passed was last seen to say.
const UNHELD: &str = "had not said its health check passes";

/// What every refusal is said to have reached.
const OUTSIDE: &str = "outside the recording, and a recorded run reaches nothing outside it";

/// One fence, the service whose id it answers to, and every container inside it.
struct Held {
    fence: Served,
    alias: String,
    inside: Vec<String>,
}

/// The run's network and every fence on it.
pub(super) struct Fences<'a> {
    serving: &'a dyn Serving,
    patience: std::time::Duration,
    network: Network,
    fence: Serve,
    held: Mutex<Vec<Held>>,
    reached: Reached,
    dropped: BTreeMap<String, String>,
}

impl<'a> Fences<'a> {
    /// The run's network, made once the engine has shown its containers hold the rules a
    /// fence installs with its let-throughs and its refusals reported and has said its
    /// host's addresses, and the fence each of its containers runs inside: answering for
    /// `names` alone and letting through to `passes` and to each stand-in among `stood`
    /// that one of `names` reaches, answering until the fences are ended, each container
    /// reaching one over TLS trusting the authority its stand-ins answer under, and each
    /// fence dropping what the containers it holds declare among `discovered`. The step and
    /// why, otherwise.
    pub(super) async fn readied(
        recorder: Recorder<'a>,
        names: &[&str],
        passes: &[Pass],
        (stood, discovered): (&[Stood], &[Discovering]),
    ) -> Result<Self, (&'static str, String)> {
        let image = recorder.fence.ok_or_else(|| {
            (
                FENCE,
                "this build's bundle pins no fence image to hold the recording inside".to_owned(),
            )
        })?;
        let reached = Reached::answered(recorder, stood, names)
            .await
            .map_err(|why| (REACHED, why))?;
        let passes: Vec<Pass> = passes.iter().chain(&reached.passes).cloned().collect();
        let engine = Engine {
            program: recorder.program,
            fetching: recorder.fetching,
        };
        probed(engine, image, &[REPORTING])
            .await
            .map_err(|unshown| (FENCE, unshown.why()))?;
        let host = asked(engine, image).await.map_err(|why| (FENCE, why))?;
        let network = recorder
            .serving
            .network()
            .await
            .map_err(|unran| (NETWORK, unran.to_string()))?;
        let Some(answered) = Answered::of(&network.subnet, &network.gateway, &network.name) else {
            recorder.serving.network_removed(&network).await;
            return Err((
                FENCE,
                format!(
                    "the engine answered the recording's network with subnet {} and gateway {}, \
                     which do not read as a subnet and a gateway inside it, so no fence could \
                     pass only what is inside it",
                    network.subnet, network.gateway
                ),
            ));
        };
        let fence = Serve {
            image: image.to_owned(),
            env: handed(&host, &answered, names, &passes),
            command: crate::fence::STACK.map(str::to_owned).to_vec(),
            user: None,
            security_opt: SECURITY.map(str::to_owned).to_vec(),
            cap_drop: DROPPED.map(str::to_owned).to_vec(),
            cap_add: crate::fence::GRANTED.map(str::to_owned).to_vec(),
            pids_limit: i64::from(PROCESSES),
            read_only: true,
            memory: Some(i64::from(crate::fence::MEMORY_MIB) * MEBIBYTE),
            devices: Vec::new(),
            binds: Vec::new(),
            tmpfs: Vec::new(),
            listens: None,
            contract: None,
            alias: String::new(),
            reaching: passes.iter().map(|pass| pass.host.clone()).collect(),
            holds: Vec::new(),
            inside: false,
            dns_search: crate::fence::SEARCHED.map(str::to_owned).to_vec(),
            checked: None,
        };
        Ok(Self {
            serving: recorder.serving,
            patience: recorder.patience,
            network,
            fence,
            held: Mutex::new(Vec::new()),
            reached,
            dropped: dropped(discovered, names),
        })
    }

    /// The container for `serve`, told each stand-in's address in the variable its
    /// `stand_in_env` names for it, started inside the fence of `beside`, where it runs
    /// inside another's network namespace and `beside` is held inside one, and inside a
    /// fence of its own on the run's network otherwise, holding its ports, which starts
    /// only once its fence says it holds its rules; why not otherwise.
    pub(super) async fn started(
        &self,
        serve: &Serve,
        beside: Option<&Served>,
    ) -> Result<Served, String> {
        let serve = &Serve {
            env: serve
                .env
                .iter()
                .cloned()
                .chain(self.reached.told(&serve.alias))
                .collect(),
            binds: serve
                .binds
                .iter()
                .cloned()
                .chain(self.reached.trusted(&serve.alias))
                .collect(),
            ..serve.clone()
        };
        crate::plugin::program::unlinked(serve.binds.iter().map(|bound| bound.source.as_path()))?;
        if let Some(holder) = beside
            .filter(|_| serve.inside)
            .and_then(|one| self.fence_of(one))
        {
            let served = self
                .serving
                .beside(&holder, serve)
                .await
                .map_err(|unran| unran.to_string())?;
            self.holding(&holder, &served);
            return Ok(served);
        }
        let fence = self
            .serving
            .on(
                &self.network,
                &Serve {
                    alias: serve.alias.clone(),
                    env: self
                        .fence
                        .env
                        .iter()
                        .cloned()
                        .chain(
                            self.dropped
                                .get(&serve.alias)
                                .map(|entries| format!("{}={entries}", crate::fence::DISCOVERY)),
                        )
                        .collect(),
                    holds: serve
                        .listens
                        .into_iter()
                        .chain(serve.contract)
                        .chain(serve.holds.iter().copied())
                        .collect(),
                    ..self.fence.clone()
                },
            )
            .await
            .map_err(|unran| format!("its fence was not started: {unran}"))?;
        let holds = |standing: Standing| async move {
            Ok::<_, String>((standing != Standing::Healthy).then(|| UNHELD.to_owned()))
        };
        let held = match until(self.serving, &fence, self.patience, &HOLDING, holds).await {
            Ok(()) => self
                .serving
                .beside(
                    &fence,
                    &Serve {
                        inside: true,
                        ..serve.clone()
                    },
                )
                .await
                .map_err(|unran| unran.to_string()),
            Err(why) => {
                let last = self.last(&fence).await;
                Err(match why.strip_prefix("it ") {
                    Some(rest) => format!("its fence {rest}{last}"),
                    None => format!("its fence was not seen to hold its rules: {why}{last}"),
                })
            }
        };
        match held {
            Ok(served) => {
                if let Ok(mut held) = self.held.lock() {
                    held.push(Held {
                        fence,
                        alias: serve.alias.clone(),
                        inside: vec![served.container.clone()],
                    });
                }
                Ok(served)
            }
            Err(why) => {
                self.serving.removed(&fence).await;
                Err(why)
            }
        }
    }

    /// The fence `served` runs inside, where it runs inside one.
    fn fence_of(&self, served: &Served) -> Option<Served> {
        self.held.lock().ok().and_then(|held| {
            held.iter()
                .find(|one| one.inside.contains(&served.container))
                .map(|one| one.fence.clone())
        })
    }

    /// `served` kept among the containers inside `fence`.
    fn holding(&self, fence: &Served, served: &Served) {
        let _ = self.held.lock().map(|mut held| {
            held.iter_mut()
                .filter(|one| one.fence.container == fence.container)
                .for_each(|one| one.inside.push(served.container.clone()));
        });
    }

    /// `served` taken off the engine, and the fence it ran inside once nothing else runs
    /// inside it.
    pub(super) async fn removed(&self, served: &Served) {
        self.serving.removed(served).await;
        let emptied = self.held.lock().ok().and_then(|mut held| {
            let at = held
                .iter()
                .position(|one| one.inside.contains(&served.container))?;
            let one = held.get_mut(at)?;
            one.inside.retain(|inside| *inside != served.container);
            one.inside.is_empty().then(|| held.remove(at).fence)
        });
        if let Some(fence) = emptied {
            self.serving.removed(&fence).await;
        }
    }

    /// Each of `served` taken off the engine with its fence in turn, then each of `joined`,
    /// the last started first, then every fence still on the engine and the run's network.
    pub(super) async fn all_removed(self, served: &[&Served], joined: &[Served]) {
        for one in served.iter().copied().chain(joined.iter().rev()) {
            self.removed(one).await;
        }
        self.ended().await;
    }

    /// Every fence still on the engine taken off it, then the run's network.
    pub(super) async fn ended(self) {
        let left: Vec<Served> = self
            .held
            .into_inner()
            .map(|held| held.into_iter().map(|one| one.fence).collect())
            .unwrap_or_default();
        for fence in &left {
            self.serving.removed(fence).await;
        }
        self.serving.network_removed(&self.network).await;
    }

    /// Each request each stand-in of the run was asked, oldest first, with `scrub` taken
    /// out of it and nothing a terminal obeys.
    pub(super) fn asked(&self, scrub: &Scrub) -> Vec<String> {
        self.reached
            .asked()
            .iter()
            .map(|line| crate::text::plain(&scrub.text(line)))
            .collect()
    }

    /// `done`, where no fence of the run has refused anything or stopped; and otherwise
    /// why `what` fails, naming what each fence refused or how it stopped, in place of
    /// whatever `done` was.
    pub(super) async fn after<T>(&self, what: &str, done: Result<T, String>) -> Result<T, String> {
        match (self.refused(what).await, done) {
            (Some(why), _) | (None, Err(why)) => Err(why),
            (None, Ok(done)) => Ok(done),
        }
    }

    /// Why `what` fails where a fence of the run refused anything or stopped, and `why`
    /// otherwise.
    pub(super) async fn why(&self, what: &str, why: String) -> String {
        self.refused(what).await.unwrap_or(why)
    }

    /// Why `what` fails, where a fence of the run stopped or the engine will not say how
    /// one stands, or where one refused a question or a connection: each name and address
    /// once, by the service whose fence refused it.
    async fn refused(&self, what: &str) -> Option<String> {
        let fences: Vec<(Served, String)> = self
            .held
            .lock()
            .map(|held| {
                held.iter()
                    .map(|one| (one.fence.clone(), one.alias.clone()))
                    .collect()
            })
            .unwrap_or_default();
        let mut reached = Vec::new();
        for (fence, alias) in &fences {
            match self.serving.standing(fence).await {
                Ok(Standing::Exited(code)) => {
                    return Some(format!(
                        "{what} ended with the fence {alias} runs inside exiting {code}{}",
                        self.last(fence).await
                    ));
                }
                Ok(Standing::Unhealthy) => {
                    return Some(format!(
                        "{what} ended with the fence {alias} runs inside no longer holding its \
                         rules{}",
                        self.last(fence).await
                    ));
                }
                Err(unran) => {
                    return Some(format!(
                        "{what} ended with the engine unable to say whether the fence {alias} \
                         runs inside holds its rules: {unran}"
                    ));
                }
                Ok(Standing::Starting | Standing::Healthy | Standing::Running) => {}
            }
            let log = self.serving.log(fence, FENCE_LINES).await;
            let mut hosts: Vec<&str> = Vec::new();
            for host in log.lines().filter_map(crate::fence::refused) {
                if !hosts.contains(&host) {
                    hosts.push(host);
                }
            }
            if !hosts.is_empty() {
                reached.push(format!("{alias} reach {}", and(&hosts)));
            }
        }
        (!reached.is_empty()).then(|| format!("{what} made {}, {OUTSIDE}", and(&reached)))
    }

    /// The last line `fence` wrote, as said after why it stopped, or nothing where it
    /// wrote none.
    async fn last(&self, fence: &Served) -> String {
        let log = self.serving.log(fence, 1).await;
        log.lines()
            .rev()
            .find(|line| !line.trim().is_empty())
            .map(|line| format!(", last writing {}", line.trim()))
            .unwrap_or_default()
    }
}

/// The environment every fence of the run is handed: the host's addresses, the run's
/// network, the names a question may ask for, each stand-in let through and its refusals
/// reported.
fn handed(
    host: &[std::net::IpAddr],
    network: &Answered,
    names: &[&str],
    passes: &[Pass],
) -> Vec<String> {
    let mut handed = vec![
        format!(
            "{}={}",
            crate::fence::HOST_ADDRESSES,
            crate::fence::addresses(host)
        ),
        format!(
            "{}={}",
            crate::fence::NETWORKS,
            crate::fence::networks([network])
        ),
        format!("{}={}", crate::fence::NAMES, names.join(",")),
        format!("{}={}", crate::fence::REPORTED, crate::fence::EVERY_REFUSAL),
    ];
    if !passes.is_empty() {
        handed.push(format!(
            "{}={}",
            crate::fence::PASSES,
            crate::fence::passes(passes)
        ));
    }
    handed
}

/// `items` in a sentence: each separated by a comma, the last by `and`.
fn and<T: AsRef<str>>(items: &[T]) -> String {
    match items.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!(
            "{} and {}",
            rest.iter()
                .map(AsRef::as_ref)
                .collect::<Vec<_>>()
                .join(", "),
            last.as_ref()
        ),
        _ => items.iter().map(AsRef::as_ref).collect(),
    }
}

#[cfg(test)]
mod tests;
