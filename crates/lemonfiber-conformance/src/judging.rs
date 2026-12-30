//! Each case of each contract a plugin's adapters speak, as its recording answers it.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use lemonfiber_contract::capabilities::identity::source;
use lemonfiber_contract::client::Witness;
use lemonfiber_contract::conformance::{filed, Case, Expect, UNKEYED};
use lemonfiber_contract::{Capability, Contracted, Offers};
use lemonfiber_ports::http::{Http, Request, Response, Unreachable, JSON};
use lemonfiber_ports::service::Failure;

use crate::recording::{self, Recording};

/// Where a plugin's conformance recordings sit, beneath its source.
pub const RECORDINGS: &str = "conformance";

/// The method every operation is asked with.
pub const ASKED_WITH: &str = "POST";

/// Why a recording whose author left its note empty establishes nothing.
const UNNOTED: &str = "carries no note of its author's saying why it is the evidence";

/// Why a recording that answers no case establishes nothing.
const UNOWED: &str = "answers no case an adapter of the plugin is asked";

/// The recordings of the two operations `identity.source@1` holds no more. One a pinned plugin
/// still carries is passed over; every other recording that answers no case is refused.
pub const LEFT: [&str; 2] = [
    "identity.source@1/claim-answers.json",
    "identity.source@1/unclaim-answers.json",
];

/// The case of `identity.source` that asks for an account by its password.
const BY_PASSWORD: &str = "whoever-answers";

/// Why an answer to it is refused where a host outside the stack holds the accounts.
const OFFERED: &str = "did not answer unsupported, and the manifest says that a host outside the \
     stack holds the accounts";

/// Why an answer that an operation is not known is refused where the adapter declares a minor
/// that holds it.
const UNKNOWN: &str = "answered that it does not know an operation of the minor it declares";

/// Why an answer to an operation the manifest does not say is offered is refused.
const UNOFFERED: &str = "answered an operation the manifest does not say it offers";

/// Why a refusal of an operation the manifest says is offered is refused, where no recording
/// of it is anything else.
const REFUSED: &str = "answered that it does not offer an operation the manifest says it offers, \
     and no recording of it answers otherwise";

/// Why an answer to an operation the manifest says no recording shows is refused.
const SHOWN: &str = "answered an operation the manifest says no recording shows answered";

/// What a recording's name ends with.
const RECORDED_AS: &str = ".json";

/// What one case's recording came to.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum Verdict {
    /// The recorded answer is one the contract declares for the case.
    Passed,
    /// It is not, in every way it is not.
    Failed {
        /// Every way the recorded answer is outside the case.
        faults: Vec<String>,
    },
    /// No recording of the case is there.
    Unrecorded,
    /// A recording is there and could not be judged, so it established nothing.
    Unproven {
        /// What stopped it being judged.
        why: String,
    },
}

/// One case, as its recording answered it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
pub struct Judged {
    /// The contract it is a case of, as `capability@major`.
    pub contract: String,
    /// The case.
    pub case: String,
    /// Where its recording is, beneath the plugin's source.
    pub recording: String,
    /// What it came to.
    pub verdict: Verdict,
    /// Why no recording shows its operation answered, where the plugin says that it offers it
    /// all the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unshown: Option<String>,
}

impl std::fmt::Display for Verdict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Passed => f.write_str("passed"),
            Self::Failed { faults } => write!(f, "failed: {}", faults.join("; ")),
            Self::Unrecorded => f.write_str("no recording answers it"),
            Self::Unproven { why } => write!(f, "unproven: {why}"),
        }
    }
}

impl std::fmt::Display for Judged {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{} — {}", self.contract, self.case, self.verdict)?;
        match &self.unshown {
            Some(why) => write!(f, "; offered, and no recording shows it: {why}"),
            None => Ok(()),
        }
    }
}

/// One adapter of a plugin, as much of it as judging asks: what it speaks, and what the
/// upstream it answers for is pinned at and files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Speaker {
    /// The adapter's service.
    pub service: String,
    /// Each contract it speaks, as `capability@major` or `capability@major.minor`.
    pub speaks: Vec<String>,
    /// What it says it offers of each of them; empty where it says nothing of it.
    pub offers: Offers,
    /// The image of the upstream it answers for, as `image@digest`, where it has one.
    pub pinned: Option<String>,
    /// The media types that upstream files.
    pub files: Vec<String>,
    /// Whether a host outside the stack holds the accounts it answers for.
    pub accounts_elsewhere: bool,
}

/// What an adapter's manifest says of whether it offers one operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stated {
    /// Nothing: the manifest says nothing of what the adapter offers.
    Nothing,
    /// That it does not offer it, which leaving it out says.
    Unoffered,
    /// That it offers it.
    Offered,
    /// That it offers it and no recording shows it answered.
    Unshown {
        /// Why none does.
        why: String,
    },
}

impl Stated {
    /// What `offers` says of `operation` of `contract`.
    fn of(offers: &Offers, contract: &str, operation: &str) -> Self {
        if offers.is_empty() {
            return Self::Nothing;
        }
        let Some(offered) = offers
            .get(contract)
            .filter(|offered| offered.operations.contains(operation))
        else {
            return Self::Unoffered;
        };
        offered
            .unshown
            .get(operation)
            .map_or(Self::Offered, |why| Self::Unshown { why: why.clone() })
    }

    /// Why an answer that is not a refusal to offer the operation is outside it, where it is.
    const fn against_an_answer(&self) -> Option<&'static str> {
        match self {
            Self::Nothing | Self::Offered => None,
            Self::Unoffered => Some(UNOFFERED),
            Self::Unshown { .. } => Some(SHOWN),
        }
    }
}

/// One recording a plugin owes: a case of a contract one of its adapters speaks.
#[derive(Debug, Clone)]
pub struct Owed<'c> {
    /// The adapter's service.
    pub service: String,
    /// The contract it speaks, as `capability@major`.
    pub contract: String,
    /// The minor the adapter declares for that contract, `0` where it names none.
    pub declared: u32,
    /// The case.
    pub case: Case<'c>,
    /// Where its recording is, beneath the plugin's source.
    pub recording: String,
    /// The image of the upstream the adapter answers for, as a recording names it.
    pub pinned: Option<String>,
    /// Whether its answer has to be that it is not offered, since a host outside the stack
    /// holds the accounts it asks for.
    pub unoffered: bool,
    /// What the manifest says of whether its operation is offered.
    pub stated: Stated,
}

/// Every recording `speakers` owe: each case of each contract `published` that one of them
/// speaks, in the order they and the contracts list them. A contract a speaker speaks that
/// `published` does not hold is the manifest's to refuse, and owes nothing here.
#[must_use]
pub fn owed<'c>(speakers: &[Speaker], published: &'c [Capability]) -> Vec<Owed<'c>> {
    let mut owed = Vec::new();
    for speaker in speakers {
        for named in &speaker.speaks {
            let Some(declared) = lemonfiber_contract::declared(named) else {
                continue;
            };
            let Some(spoken) = published
                .iter()
                .find(|one| one.name == declared.capability && one.major == declared.major)
            else {
                continue;
            };
            let contract = lemonfiber_contract::spoken(spoken.name, spoken.major);
            owed.extend(filed(spoken, &speaker.files).into_iter().map(|case| Owed {
                service: speaker.service.clone(),
                contract: contract.clone(),
                declared: declared.minor,
                recording: recording_of(&contract, &case.case),
                unoffered: speaker.accounts_elsewhere
                    && (spoken.name, spoken.major) == (source::CAPABILITY, source::MAJOR)
                    && case.case == BY_PASSWORD,
                stated: Stated::of(&speaker.offers, &contract, case.operation.name),
                case,
                pinned: speaker.pinned.clone(),
            }));
        }
    }
    owed
}

/// Every recording `speakers` owe, as the recording beneath `root` answers it, then every
/// file beneath its recordings that answers none of them, unproven.
pub async fn judged(root: &Path, speakers: &[Speaker], published: &[Capability]) -> Vec<Judged> {
    let owed = owed(speakers, published);
    let mut read = Vec::new();
    for one in &owed {
        read.push(if root.join(&one.recording).exists() {
            match recording::read(root, &one.recording) {
                Ok(recorded) => verdict_of(one, &recorded).await,
                Err(unrunnable) => Read::unasked(unproven(&unrunnable.0)),
            }
        } else if one.case.since > recorded_minor(root, &owed, one).max(one.declared) {
            Read::unasked(Verdict::Passed)
        } else {
            Read::unasked(Verdict::Unrecorded)
        });
    }
    let refused = offered_and_refused(&owed, &read);
    let mut judged: Vec<Judged> = owed
        .iter()
        .zip(read)
        .zip(refused)
        .map(|((one, read), refused)| Judged {
            contract: one.contract.clone(),
            case: one.case.case.clone(),
            recording: one.recording.clone(),
            unshown: match &one.stated {
                Stated::Unshown { why } if read.answers == Some(false) => Some(why.clone()),
                _ => None,
            },
            verdict: if refused {
                faulted(read.verdict, REFUSED)
            } else {
                read.verdict
            },
        })
        .collect();
    judged.extend(unowed(root, &owed));
    judged
}

/// What reading one recording came to.
struct Read {
    /// What its case came to.
    verdict: Verdict,
    /// Whether it answers its operation, or refuses to offer it; none where it was not read as
    /// an answer to it.
    answers: Option<bool>,
}

impl Read {
    /// `verdict`, reached without an answer to the operation.
    const fn unasked(verdict: Verdict) -> Self {
        Self {
            verdict,
            answers: None,
        }
    }
}

/// Of each case in `owed`, whether its recording in `read` refuses an operation its manifest
/// says is offered, and no case of that operation answers it.
fn offered_and_refused(owed: &[Owed<'_>], read: &[Read]) -> Vec<bool> {
    let asked = |one: &Owed<'_>| {
        (
            one.service.clone(),
            one.contract.clone(),
            one.case.operation.name,
        )
    };
    let answered: BTreeSet<_> = owed
        .iter()
        .zip(read)
        .filter(|(_, read)| read.answers == Some(true))
        .map(|(one, _)| asked(one))
        .collect();
    owed.iter()
        .zip(read)
        .map(|(one, read)| {
            one.stated == Stated::Offered
                && read.answers == Some(false)
                && !answered.contains(&asked(one))
        })
        .collect()
}

/// `verdict` with `fault` beside whatever failed it already.
fn faulted(verdict: Verdict, fault: &str) -> Verdict {
    let mut faults = match verdict {
        Verdict::Failed { faults } => faults,
        _ => Vec::new(),
    };
    faults.push(fault.to_owned());
    Verdict::Failed { faults }
}

/// [`judged`] driven to its end where nothing else awaits: a build script, which has no
/// runtime of its own. The client bounds every answer in time, so it runs on a runtime
/// of one thread with a clock.
///
/// # Errors
///
/// Where that runtime cannot be made.
pub fn judged_now(
    root: &Path,
    speakers: &[Speaker],
    published: &[Capability],
) -> std::io::Result<Vec<Judged>> {
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .map(|runtime| runtime.block_on(judged(root, speakers, published)))
}

/// Where the recording of `case` of `contract` sits, beneath the plugin's source.
#[must_use]
pub fn recording_of(contract: &str, case: &str) -> String {
    format!("{RECORDINGS}/{contract}/{case}{RECORDED_AS}")
}

/// Each file beneath `root`'s recordings that is the recording of no case `owed` names and is
/// not among [`LEFT`], unproven for it, in the order of its name.
fn unowed(root: &Path, owed: &[Owed<'_>]) -> Vec<Judged> {
    held(root)
        .into_iter()
        .filter(|named| !LEFT.contains(&named.as_str()))
        .map(|named| (format!("{RECORDINGS}/{named}"), named))
        .filter(|(recording, _)| owed.iter().all(|one| one.recording != *recording))
        .map(|(recording, named)| {
            let (contract, file) = named.rsplit_once('/').unwrap_or(("", &named));
            Judged {
                contract: contract.to_owned(),
                case: file.strip_suffix(RECORDED_AS).unwrap_or(file).to_owned(),
                recording,
                verdict: unproven(UNOWED),
                unshown: None,
            }
        })
        .collect()
}

/// Every file beneath `root`'s recordings, by its path beneath them, sorted. A link is
/// listed where it stands and never followed, the recordings' own directory included.
fn held(root: &Path) -> Vec<String> {
    let mut held = Vec::new();
    let mut waiting = vec![String::new()];
    while let Some(dir) = waiting.pop() {
        let at = if dir.is_empty() {
            root.join(RECORDINGS)
        } else {
            root.join(RECORDINGS).join(&dir)
        };
        let entries = std::fs::symlink_metadata(&at)
            .ok()
            .filter(std::fs::Metadata::is_dir)
            .and_then(|_| std::fs::read_dir(&at).ok());
        for entry in entries.into_iter().flatten().flatten() {
            let name = entry.file_name();
            let named = if dir.is_empty() {
                name.to_string_lossy().into_owned()
            } else {
                format!("{dir}/{}", name.to_string_lossy())
            };
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                waiting.push(named);
            } else {
                held.push(named);
            }
        }
    }
    held.sort();
    held
}

/// The highest minor among the operations of `one`'s contract its adapter holds a
/// recording for: the minor of the core it was recorded against. An operation added after
/// it, and after the minor the adapter declares, is not a case of that minor.
fn recorded_minor(root: &Path, owed: &[Owed<'_>], one: &Owed<'_>) -> u32 {
    owed.iter()
        .filter(|other| other.service == one.service && other.contract == one.contract)
        .filter(|other| root.join(&other.recording).exists())
        .map(|other| other.case.since)
        .max()
        .unwrap_or_default()
}

/// What `recording` comes to for the case `one` owes.
async fn verdict_of(one: &Owed<'_>, recording: &Recording) -> Read {
    match answer_in(one, recording) {
        Err(why) => Read::unasked(unproven(&why)),
        Ok(response) => read_of(one, response).await,
    }
}

/// The answer `recording` holds to the case `one` owes, or why it establishes nothing.
fn answer_in<'r>(
    one: &Owed<'_>,
    recording: &'r Recording,
) -> Result<&'r recording::Answer, String> {
    let case = &one.case;
    let Some(pinned) = one.pinned.as_deref() else {
        return Err("the adapter names no upstream it was recorded against".to_owned());
    };
    if recording.recorded_from != pinned {
        return Err(format!(
            "was recorded from {}, and the upstream it fronts is pinned at {pinned}",
            recording.recorded_from
        ));
    }
    let recording::Of::Request {
        request: asked,
        response,
    } = &recording.of
    else {
        return Err(format!(
            "records a run, {}, and a contract's case is asked over a request",
            recording::of(recording)
        ));
    };
    let path = case.operation.path();
    if asked.method != ASKED_WITH || asked.path != path || asked.accept.as_deref() != Some(JSON) {
        return Err(format!(
            "records {}, and the case asks {}",
            recording::said(&asked.method, &asked.path, asked.accept.as_deref()),
            recording::said(ASKED_WITH, &path, Some(JSON))
        ));
    }
    if recording::authored(&recording.note).is_empty() {
        return Err(UNNOTED.to_owned());
    }
    Ok(response)
}

/// What `response`, recorded for the case `one` owes, comes to.
async fn read_of(one: &Owed<'_>, response: &recording::Answer) -> Read {
    let case = &one.case;
    match case.expect {
        Expect::Status(statuses) if statuses.contains(&response.status) && case.keyed => {
            answering(one, Vec::new(), true)
        }
        Expect::Status(statuses) if statuses.contains(&response.status) => {
            Read::unasked(Verdict::Passed)
        }
        Expect::Status(statuses) => Read::unasked(Verdict::Failed {
            faults: vec![format!(
                "answered {}, and a call without the key is refused with {statuses:?}",
                response.status
            )],
        }),
        Expect::Conforms if UNKEYED.contains(&response.status) => Read::unasked(Verdict::Failed {
            faults: vec!["refused the plugin's own key".to_owned()],
        }),
        Expect::Conforms => {
            let told = Arc::new(Told::default());
            let client = Contracted::new(
                Arc::new(Replayed(answered(response))),
                "http://recorded",
                &one.service,
                "recorded",
            )
            .witnessed_by(told.clone());
            let answer = case.operation.judged(&client).await;
            let mut faults = told.said();
            let is_offered = !matches!(answer, Err(Failure::Unsupported { .. }));
            faults.extend((one.unoffered && is_offered).then_some(OFFERED.to_owned()));
            let is_known = !matches!(
                answer,
                Err(Failure::Unsupported {
                    behind: Some(_),
                    ..
                })
            );
            let is_declared = case.operation.since <= one.declared;
            faults.extend((is_declared && !is_known).then_some(UNKNOWN.to_owned()));
            answering(one, faults, is_offered)
        }
    }
}

/// What the case `one` owes comes to where its recording `answers` its operation, or refuses
/// to offer it, and reading it found `faults`.
fn answering(one: &Owed<'_>, mut faults: Vec<String>, answers: bool) -> Read {
    let against = one.stated.against_an_answer().filter(|_| answers);
    faults.extend(against.map(str::to_owned));
    Read {
        verdict: verdict(faults),
        answers: Some(answers),
    }
}

/// A case's verdict from what was told of reading its answer.
///
/// An answer the contract declares passes, a refusal it declares included, as an upstream
/// refusing the credential the adapter holds for it. One outside the contract fails with
/// what was outside it.
fn verdict(told: Vec<String>) -> Verdict {
    if told.is_empty() {
        Verdict::Passed
    } else {
        Verdict::Failed { faults: told }
    }
}

/// Unproven, for `why`.
fn unproven(why: &str) -> Verdict {
    Verdict::Unproven {
        why: why.to_owned(),
    }
}

/// The recorded answer, as a transport hands it back.
fn answered(answer: &recording::Answer) -> Response {
    Response {
        status: answer.status,
        headers: answer
            .headers
            .iter()
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect(),
        body: answer
            .json
            .as_ref()
            .map(ToString::to_string)
            .or_else(|| answer.body_starts_with.clone())
            .unwrap_or_default(),
    }
}

/// A transport answering every request with one recorded answer.
struct Replayed(Response);

#[async_trait]
impl Http for Replayed {
    async fn send(&self, _request: &Request) -> Result<Response, Unreachable> {
        Ok(self.0.clone())
    }
}

/// Everything the client said was outside the contract.
#[derive(Default)]
struct Told(Mutex<Vec<String>>);

impl Told {
    fn said(&self) -> Vec<String> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Witness for Told {
    fn nonconforming(&self, _operation: &str, why: &str) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(why.to_owned());
    }
}

#[cfg(test)]
mod tests;
