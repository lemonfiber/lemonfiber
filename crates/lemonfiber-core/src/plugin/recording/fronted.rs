//! A service an adapter of the plugin fronts, recorded with that adapter beside it: the
//! upstream served fresh from its pin, the adapter started from its own pin, or the image
//! a check names in its place, on the same network with the key lemonfiber mints for it,
//! the first run performed through the adapter, the upstream's own requests asked, and
//! every case of each contract the adapter speaks asked of it in the order the contract
//! publishes them, a contract after every one whose answers its cases read and a case the
//! first run already asked answered by what the first run heard.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use lemonfiber_contract::Contracted;
use lemonfiber_manifest::container::Secret;
use lemonfiber_plugin::Health;
use serde_json::Value;

use super::addressed::Addressed;
use super::asked::{answered, kept, Item, Service};
use super::fenced::Fences;
use super::joined;
use super::scrubbed::Scrub;
use super::served::{answering, healthy, LOG_LINES, WAITING};
use super::{Failed, Recorder};
use crate::fence::Pass;
use crate::plugin::conforming::ASKED_WITH;
use crate::plugin::container::LOOPBACK;
use crate::plugin::installed::Placed;
use crate::plugin::program::{Starting, Throwaway};
use crate::plugin::recorded::{Answer, Asked};
use crate::plugin::standing_in::Stood;
use crate::ports::http::{Http, Method, Request, Response, JSON};
use crate::ports::serving::{Serve, Served};
use filling::Filling;
use preparing::Prepared;
use rehearsing::{rehearsal, rehearsed, REHEARSAL};
use serving::{parties, serves};
use speaking::{contracts, fixture, named};
use tapped::Tapped;

mod claiming;
mod enveloping;
mod filling;
mod first_run;
mod preparing;
mod rehearsing;
mod replaying;
mod serving;
mod speaking;
mod tapped;

pub(in crate::plugin) use filling::handed_over;
pub(super) use speaking::fixtures;

/// The contract whose first run the adapter performs, as the seed performs it.
fn identity() -> String {
    use lemonfiber_contract::capabilities::identity::source;
    lemonfiber_contract::spoken(source::CAPABILITY, source::MAJOR)
}

/// One case of a contract, as it was asked and answered.
#[derive(Debug, Clone)]
pub(super) struct Case {
    /// The contract, as `<capability>@<major>`.
    pub(super) contract: String,
    /// The case.
    pub(super) called: String,
    /// What was asked.
    pub(super) asked: Asked,
    /// What the adapter answered, scrubbed.
    pub(super) answer: Answer,
    /// The schema of what the case's operation answers.
    pub(super) answered: Value,
    /// The host outside the stack it reaches, where it is left as recorded.
    pub(super) left: Option<String>,
}

impl Case {
    /// What names it.
    pub(super) fn named(&self) -> String {
        named(&self.contract, &self.called)
    }

    /// Where its recording sits beneath the plugin's source.
    pub(super) fn fixture(&self) -> String {
        fixture(&self.contract, &self.called)
    }
}

/// The adapter that fronts a service, and how it is placed.
#[derive(Clone, Copy)]
pub(super) struct Fronting<'a> {
    /// The adapter.
    pub(super) service: &'a lemonfiber_plugin::Service,
    /// How installing it places it.
    pub(super) placed: &'a Placed,
    /// The sibling it configures as its upstream's rehearsal instance, and how installing
    /// it places it, where it names one.
    pub(super) rehearsal: Option<(&'a lemonfiber_plugin::Service, &'a Placed)>,
}

/// What the upstream answered each of its requests and the adapter each case, scrubbed.
pub(super) async fn answers(
    recorder: Recorder<'_>,
    root: &Path,
    service: Service<'_>,
    adapter: Fronting<'_>,
    items: &[&Item<'_>],
) -> Result<(Vec<Answer>, Vec<Case>), Failed> {
    let (upstream, health, secrets) = (service.placed, service.health, service.secrets);
    let failing = |fault: Faulted| Failed {
        service: upstream.service.clone(),
        step: fault.step,
        why: crate::text::plain(&fault.why),
        log: Vec::new(),
    };
    let prepared = Prepared::of(recorder, root, upstream, adapter, secrets, service.siblings)
        .map_err(failing)?;
    let envelope = enveloping::guards(adapter.placed)
        .then(enveloping::declared)
        .transpose()
        .map_err(failing)?;
    let (passes, answering) = parties(recorder, adapter, upstream, envelope.is_some())
        .await
        .map_err(failing)?;
    let reaching: Vec<String> = passes.iter().map(|pass| pass.host.clone()).collect();
    let rehearsal = rehearsal(adapter, &prepared, &reaching);
    let (serve, apart) = serves(recorder, upstream, adapter, &prepared, reaching);
    let alone = apart.is_none();
    let (fences, served, joined) = fenced(
        recorder,
        &prepared,
        (&serve, rehearsal.as_ref(), apart.as_ref()),
        (&passes, service.stood),
    )
    .await
    .map_err(|(fault, log)| Failed {
        log,
        ..failing(fault)
    })?;
    let (sibling, beside) = came_up(
        recorder,
        &fences,
        adapter,
        (rehearsal.as_ref(), apart.as_ref()),
        &served,
    )
    .await;
    let outcome = match &beside {
        Ok(fronting) => {
            Asking {
                recorder,
                fences: &fences,
                upstream,
                health,
                served: &served,
                fronting,
                adapter,
                held: prepared.held(),
                key: &prepared.key,
                made: &prepared.made,
                envelope: envelope.as_ref(),
                certificate: prepared.certificate.as_ref(),
                root,
                secrets,
                joined: &joined,
            }
            .asked(items)
            .await
        }
        Err((step, why)) => Err(Faulted::new(
            step,
            fences.why(STARTING, why.clone()).await,
            prepared.made.clone(),
        )),
    };
    let finished = match outcome {
        Ok(answered) => Ok(answered),
        Err(fault) => {
            let log = recorder.serving.log(&served, LOG_LINES).await;
            let scrub = Scrub::of(&fault.made, Some(&served)).and_all(&joined);
            let scrub = match &beside {
                Ok(fronting) => scrub.and_served(fronting),
                Err(_) => scrub,
            };
            Err(Failed {
                log: scrub.text(&log).lines().map(crate::text::plain).collect(),
                ..failing(Faulted::new(
                    &scrub.text(&fault.step),
                    scrub.text(&fault.why),
                    Vec::new(),
                ))
            })
        }
    };
    let fronting = beside.as_ref().ok().filter(|_| !alone);
    let done: Vec<&Served> = fronting
        .into_iter()
        .chain(&sibling)
        .chain([&served])
        .collect();
    fences.all_removed(&done, &joined).await;
    drop(answering);
    finished
}

/// The run's fences readied for each of `prepared`'s siblings, `serve`, its rehearsal and
/// the adapter served apart from it, letting through to `passes` and each of `stood` they
/// reach, and `serve` started
/// inside its own after the siblings: the fences, `serve` and each sibling; or the fault
/// and the last lines a sibling wrote, with every fence and the run's network removed.
async fn fenced<'a>(
    recorder: Recorder<'a>,
    prepared: &Prepared<'_>,
    (serve, rehearsal, apart): (&Serve, Option<&Serve>, Option<&Serve>),
    (passes, stood): (&[Pass], &[Stood]),
) -> Result<(Fences<'a>, Served, Vec<Served>), (Faulted, Vec<String>)> {
    let names: Vec<&str> = prepared
        .siblings
        .iter()
        .map(|(_, sibling)| sibling)
        .chain([serve])
        .chain(rehearsal)
        .chain(apart)
        .map(|one| one.alias.as_str())
        .collect();
    let fences = Fences::readied(recorder, &names, passes, stood)
        .await
        .map_err(|(step, why)| (Faulted::new(step, why, Vec::new()), Vec::new()))?;
    match joined::started_after(recorder, &fences, &prepared.siblings, serve, &prepared.made).await
    {
        Ok((served, joined)) => Ok((fences, served, joined)),
        Err(unstarted) => {
            fences.ended().await;
            Err((
                Faulted::new(unstarted.step, unstarted.why, Vec::new()),
                unstarted.log,
            ))
        }
    }
}

/// The adapter's rehearsal sibling started beside `served` from `rehearsal`, and the
/// container the adapter answers in: `served` itself, or `apart` started beside it where
/// the adapter is served apart from its upstream; the step and why where either did not
/// come up.
async fn came_up(
    recorder: Recorder<'_>,
    fences: &Fences<'_>,
    adapter: Fronting<'_>,
    (rehearsal, apart): (Option<&Serve>, Option<&Serve>),
    served: &Served,
) -> (Option<Served>, Result<Served, (&'static str, String)>) {
    let (sibling, unrehearsed) = rehearsed(recorder, fences, adapter, rehearsal, served).await;
    let beside = match (unrehearsed, apart) {
        (Some(why), _) => Err((REHEARSAL, why)),
        (None, None) => Ok(served.clone()),
        (None, Some(apart)) => fences
            .started(apart, Some(served))
            .await
            .map_err(|why| (ADAPTER, why)),
    };
    (sibling, beside)
}

/// What starting the adapter and its rehearsal is called where a fence refused something
/// meanwhile.
const STARTING: &str = "starting the adapter";

/// The step performing the first run through the adapter.
const FIRST_RUN: &str = "first run";

/// The step claiming the upstream through the adapter.
const CLAIM: &str = "claim";

/// The step starting the adapter's container.
const ADAPTER: &str = "adapter's container";

/// A step that failed, why, and every credential the run had made by then.
struct Faulted {
    step: String,
    why: String,
    made: Vec<String>,
}

impl Faulted {
    fn new(step: &str, why: String, made: Vec<String>) -> Self {
        Self {
            step: step.to_owned(),
            why,
            made,
        }
    }
}

/// What turns why `step` failed into its fault, before anything was made.
fn refused(step: &'static str) -> impl Fn(String) -> Faulted {
    move |why| Faulted::new(step, why, Vec::new())
}

/// Where the adapter is asked, and through what.
struct Reached {
    /// The adapter's address on the loopback interface.
    base: String,
    /// A transport to it.
    adapter: Arc<dyn Http>,
    /// It, asked over its contracts under the plugin's key.
    asked: Contracted,
    /// A transport to the upstream, addressed as the stack addresses it.
    upstream: Arc<dyn Http>,
}

/// Everything asking the upstream and its adapter reaches them through.
struct Asking<'a> {
    recorder: Recorder<'a>,
    fences: &'a Fences<'a>,
    upstream: &'a Placed,
    health: Option<&'a Health>,
    served: &'a Served,
    fronting: &'a Served,
    adapter: Fronting<'a>,
    held: &'a Throwaway,
    key: &'a str,
    made: &'a [String],
    envelope: Option<&'a lemonfiber_ports::service::Declared>,
    certificate: Option<&'a (String, String)>,
    root: &'a Path,
    secrets: &'a [Secret],
    joined: &'a [Served],
}

impl Asking<'_> {
    /// Every answer, once both are healthy and the first run is done, scrubbed.
    async fn asked(&self, items: &[&Item<'_>]) -> Result<(Vec<Answer>, Vec<Case>), Faulted> {
        let mut made = self.made.to_vec();
        let reached = match self.ready().await {
            Ok(reached) => self
                .fences
                .after(WAITING, Ok(reached))
                .await
                .map_err(|why| Faulted::new("health", why, made.clone()))?,
            Err((step, why)) => {
                return Err(Faulted::new(
                    step,
                    self.fences.why(WAITING, why).await,
                    made,
                ))
            }
        };
        if let Some(declared) = self.envelope {
            let enveloped = self.enveloped(&reached, declared).await;
            self.fences
                .after(enveloping::STEP, enveloped)
                .await
                .map_err(|why| Faulted::new(enveloping::STEP, why, made.clone()))?;
        }
        let contracts = contracts(self.adapter.service);
        let claimed = contracts
            .iter()
            .any(|(spoken, _)| *spoken == claiming::owning());
        let mut heard = BTreeMap::new();
        if !claimed && contracts.iter().any(|(spoken, _)| *spoken == identity()) {
            let ran = self.first_run(&reached).await;
            let (password, first) = self
                .fences
                .after(FIRST_RUN, ran)
                .await
                .map_err(|why| Faulted::new(FIRST_RUN, why, made.clone()))?;
            made.push(password);
            heard = first;
        }
        if claimed && !self.claim_left() {
            let claimed = self.claimed(&reached).await;
            heard.extend(
                self.fences
                    .after(CLAIM, claimed)
                    .await
                    .map_err(|why| Faulted::new(CLAIM, why, made.clone()))?,
            );
        }
        let scrub = Scrub::of(&made, Some(self.served))
            .and_served(self.fronting)
            .and_all(self.joined);
        let mut upstream = Vec::new();
        for item in items {
            let step = format!("asking {}", item.named);
            let port = self.served.port.ok_or_else(|| {
                Faulted::new(
                    &step,
                    "it publishes no port, so there is nowhere to ask it".to_owned(),
                    made.clone(),
                )
            })?;
            let answer = answered(reached.upstream.as_ref(), port, item, &scrub).await;
            let answer = self
                .fences
                .after(&item.named, answer)
                .await
                .map_err(|why| Faulted::new(&step, why, made.clone()))?;
            upstream.push(answer);
        }
        let mut filling = Filling {
            random: self.recorder.random,
            held: self.held,
            answers: BTreeMap::new(),
            made,
            hashed: Vec::new(),
            certificate: self.certificate.cloned(),
            claimed,
        };
        let asked = self
            .every_case(&reached, &mut filling, &contracts, &heard)
            .await?;
        self.scrubbed(upstream, asked, filling.made, &filling.hashed)
    }

    /// The guard handed the envelope its own requests are asked under, over its contract.
    async fn enveloped(
        &self,
        reached: &Reached,
        declared: &lemonfiber_ports::service::Declared,
    ) -> Result<(), String> {
        use crate::ports::service::Guarding;
        let guard =
            lemonfiber_contract::capabilities::stream::guard::Adapter(reached.asked.clone());
        guard
            .guard(&enveloping::guarded(declared.clone()))
            .await
            .map_err(|failure| failure.to_string())
    }

    /// The adapter at `base` through `http`, asked over its contracts under the plugin's key.
    fn contracted(&self, http: Arc<dyn Http>, base: &str) -> Contracted {
        Contracted::new(http, base, &self.adapter.placed.service, self.key)
    }

    /// The upstream healthy and the adapter ready, and where each is asked; or the step
    /// that failed and why. An upstream that runs only at the times its schedule names is
    /// not running, so its health is not waited on.
    async fn ready(&self) -> Result<Reached, (&'static str, String)> {
        let upstream = Addressed::to(
            self.recorder.transport.opened(),
            LOOPBACK,
            super::served::inside(self.upstream),
        );
        let serving = self.recorder.serving;
        if self.upstream.fields.schedule.is_none() {
            healthy(
                serving,
                upstream.as_ref(),
                self.health,
                self.served,
                self.recorder.patience,
            )
            .await
            .map_err(|why| ("health", why))?;
        }
        let adapter = self.recorder.transport.opened();
        let base = self
            .fronting
            .contract
            .or(self.fronting.port)
            .map(|port| format!("http://{LOOPBACK}:{port}"))
            .ok_or((
                "adapter's health",
                "it publishes no port, so nothing can ask it".to_owned(),
            ))?;
        let asked = self.contracted(Arc::clone(&adapter), &base);
        answering(serving, &asked, self.fronting, self.recorder.patience)
            .await
            .map_err(|why| ("adapter's health", why))?;
        Ok(Reached {
            base,
            adapter,
            asked,
            upstream,
        })
    }

    /// One case and what the adapter answered it: what the first run heard where it asked
    /// the case under the key already, and the case asked with its placeholders filled
    /// otherwise. Every credential the contract says the answer holds is kept among what
    /// the run made, so it is scrubbed.
    async fn case(
        &self,
        reached: &Reached,
        filling: &mut Filling<'_>,
        spoken: &str,
        case: &lemonfiber_contract::conformance::Case<'_>,
        heard: &BTreeMap<String, Response>,
    ) -> Result<Case, String> {
        let url = format!("{}{}", reached.base, case.operation.path());
        let unasked = filling.unasked(&case.asks, &self.adapter.service.speaks);
        let response = match (unasked, heard.get(&url).filter(|_| case.keyed)) {
            (Some(answered), _) => answered,
            (None, Some(first)) => first.clone(),
            (None, None) => self.posted(reached, filling, case, url).await?,
        };
        let answer: Value = serde_json::from_str(&response.body).unwrap_or(Value::Null);
        filling.made.extend(issued(case.operation.secret, &answer));
        filling
            .answers
            .insert(format!("{spoken}/{}", case.case), answer);
        Ok(Case {
            contract: spoken.to_owned(),
            called: case.case.clone(),
            asked: Asked {
                method: ASKED_WITH.to_owned(),
                path: case.operation.path(),
                accept: Some(JSON.to_owned()),
                headers: std::collections::BTreeMap::new(),
            },
            answer: kept(&response),
            answered: case.operation.answered.as_value().clone(),
            left: None,
        })
    }

    /// `case` posted to the adapter at `url` with its placeholders filled, and what it
    /// answered within its operation's deadline.
    async fn posted(
        &self,
        reached: &Reached,
        filling: &mut Filling<'_>,
        case: &lemonfiber_contract::conformance::Case<'_>,
        url: String,
    ) -> Result<Response, String> {
        let filled = filling.filled(&case.asks)?;
        let key = case.keyed.then(|| {
            (
                crate::endpoint::AUTHORIZATION.to_owned(),
                format!("Bearer {}", self.key),
            )
        });
        let request = Request {
            method: Method::Post,
            url,
            headers: [
                ("Content-Type".to_owned(), JSON.to_owned()),
                ("Accept".to_owned(), JSON.to_owned()),
            ]
            .into_iter()
            .chain(key)
            .collect(),
            body: Some(filled.value.to_string()),
            pinned: None,
            deadline: Some(case.operation.bounds.deadline),
        };
        let response = reached
            .adapter
            .send(&request)
            .await
            .map_err(|unreachable| unreachable.reason)?;
        if (200..300).contains(&response.status) {
            filling.keep_minted(&filled.minted)?;
        }
        Ok(response)
    }

    /// Every answer scrubbed of what the run made and both containers' identity, with the
    /// hash of each credential minted for a case in `hashed` written as its placeholder, or
    /// nothing where one still holds any of it.
    fn scrubbed(
        &self,
        upstream: Vec<Answer>,
        asked: Vec<Case>,
        made: Vec<String>,
        hashed: &[String],
    ) -> Result<(Vec<Answer>, Vec<Case>), Faulted> {
        let scrub = Scrub::of(&made, Some(self.served))
            .and_served(self.fronting)
            .and_all(self.joined)
            .and_hashed(hashed);
        let upstream: Vec<Answer> = upstream
            .into_iter()
            .map(|answer| scrub.answer(answer))
            .collect();
        let cases: Vec<Case> = asked
            .into_iter()
            .map(|case| Case {
                answer: scrub.answer(case.answer),
                ..case
            })
            .collect();
        let text: String = upstream
            .iter()
            .chain(cases.iter().map(|case| &case.answer))
            .map(|answer| serde_json::to_string(answer).unwrap_or_default())
            .collect();
        if scrub.holds(&text) {
            return Err(Faulted::new(
                "scrubbing",
                "what was answered still holds a credential or a container's identity once \
                 scrubbed, so nothing is written"
                    .to_owned(),
                made,
            ));
        }
        Ok((upstream, cases))
    }
}

/// The string at each of `secret`'s pointers in `answer`, where it holds one.
fn issued(secret: &[&str], answer: &Value) -> Vec<String> {
    secret
        .iter()
        .filter_map(|pointer| answer.pointer(pointer).and_then(Value::as_str))
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
pub(super) mod tests;
