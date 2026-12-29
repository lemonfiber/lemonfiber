//! Each host outside the stack a recording's services reach, answered by its stand-in on
//! this machine on a port it chooses, one for every port the hosts are reached on, each
//! host by the name it is asked by; and the authority its TLS stand-ins answer under,
//! mounted where each service reaching one over TLS trusts it; and each request each of them
//! was asked, said with every credential it could carry withheld.

use std::collections::BTreeMap;

use crate::certificate::stood_in;
use crate::error::withheld::{is_secret, without_credentials, REDACTED as WITHHELD};
use crate::fence::Pass;
use crate::plugin::program::Throwaway;
use crate::plugin::standing_in::Stood;
use crate::ports::serving::{Answering, Asked, Body, Bound, Host, Hosts, Said, StandIn};

use super::Recorder;

/// The step a service fails at where a stand-in it reaches could not answer.
pub(super) const REACHED: &str = "hosts outside the stack";

/// What the authority's certificate is called in the throwaway it is mounted from.
const AUTHORITY: &str = "authority.pem";

/// What a request naming no host is said to have asked for in place of one.
const NAMELESS: &str = "(no host named)";

/// Each stand-in answering for one run, removed with it.
#[derive(Default)]
pub(super) struct Reached {
    /// Each one answering, which stops when it is dropped, and whether over TLS.
    answering: Vec<(bool, Box<dyn Answering>)>,
    /// Each host a fence of the run lets through to the one answering for it.
    pub(super) passes: Vec<Pass>,
    /// Where the authority's certificate is held, where a stand-in answers over TLS.
    authority: Option<Throwaway>,
    /// Each service reaching one over TLS, by its id, and where it trusts the authority.
    trusting: Vec<(String, String)>,
    /// Each service told a stand-in's address, by its id, and the variable it is told it
    /// in, as `NAME=address`.
    telling: Vec<(String, String)>,
}

impl Reached {
    /// Every stand-in that one of `services` names among `stood` answering, the hosts
    /// reached on one port together, over TLS under an authority made for the run where
    /// they are reached so.
    ///
    /// # Errors
    ///
    /// Why the authority could not be made or held, or a stand-in could not answer.
    pub(super) async fn answered(
        recorder: Recorder<'_>,
        stood: &[Stood],
        services: &[&str],
    ) -> Result<Self, String> {
        let mine: Vec<&Stood> = stood
            .iter()
            .filter(|one| services.contains(&one.service.as_str()))
            .collect();
        let encrypted: Vec<String> = mine
            .iter()
            .filter(|one| one.stand_in.tls)
            .map(|one| one.host.to_ascii_lowercase())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        let mut reached = Self::default();
        let made = if encrypted.is_empty() {
            None
        } else {
            let named: Vec<&str> = encrypted.iter().map(String::as_str).collect();
            let made = stood_in::made(&named).map_err(unmade)?;
            let held = Throwaway::of(None, recorder.random)?;
            held.hold(AUTHORITY, &made.authority)?;
            held.readable(AUTHORITY)?;
            reached.authority = Some(held);
            Some(made.tls)
        };
        for (port, sharing) in by_port(&mine) {
            let tls = made.is_some() && sharing.iter().any(|one| one.stand_in.tls);
            let stand_in = StandIn {
                port: 0,
                tls: made
                    .clone()
                    .filter(|_| sharing.iter().any(|one| one.stand_in.tls)),
                hosts: Hosts::Named(
                    sharing
                        .iter()
                        .map(|one| (one.host.clone(), host(one)))
                        .collect(),
                ),
            };
            let answering = recorder
                .serving
                .stand_in(&stand_in)
                .await
                .map_err(|unran| {
                    let hosts: Vec<&str> = sharing.iter().map(|one| one.host.as_str()).collect();
                    format!(
                        "the stand-in for {} did not answer: {unran}",
                        hosts.join(", ")
                    )
                })?;
            for one in &sharing {
                reached.passes.push(Pass {
                    host: one.host.clone(),
                    port,
                    answered: Some(answering.port()),
                });
                if let Some(trusts) = one.trusts.as_ref().filter(|_| one.stand_in.tls) {
                    if !reached
                        .trusting
                        .iter()
                        .any(|(service, _)| *service == one.service)
                    {
                        reached.trusting.push((one.service.clone(), trusts.clone()));
                    }
                }
            }
            reached.answering.push((tls, answering));
        }
        for one in &mine {
            let address = one.address();
            for told in &one.told {
                let named = format!("{}=", told.name);
                if !reached.telling.iter().any(|(service, variable)| {
                    *service == told.service && variable.starts_with(&named)
                }) {
                    reached
                        .telling
                        .push((told.service.clone(), format!("{named}{address}")));
                }
            }
        }
        Ok(reached)
    }

    /// The authority's certificate mounted read-only where the service `alias` trusts it,
    /// where it reaches a stand-in over TLS.
    pub(super) fn trusted(&self, alias: &str) -> Option<Bound> {
        let held = self.authority.as_ref()?;
        self.trusting
            .iter()
            .find(|(service, _)| service == alias)
            .map(|(_, trusts)| Bound {
                source: held.path().join(AUTHORITY),
                target: trusts.clone(),
                read_only: true,
            })
    }

    /// Each request each stand-in was asked, oldest first, one stand-in after another, as
    /// [`heard`] says it.
    pub(super) fn asked(&self) -> Vec<String> {
        self.answering
            .iter()
            .flat_map(|(tls, one)| {
                one.asked()
                    .into_iter()
                    .map(move |asked| heard(*tls, &asked))
            })
            .collect()
    }

    /// Each variable the service `alias` is told a stand-in's address in, as `NAME=address`.
    pub(super) fn told<'r>(&'r self, alias: &'r str) -> impl Iterator<Item = String> + 'r {
        self.telling
            .iter()
            .filter(move |(service, _)| service == alias)
            .map(|(_, variable)| variable.clone())
    }
}

/// `asked`, asked of a stand-in over TLS where `tls` holds, as one line: its method, the
/// address it asked at with any login and any path segment that is a key withheld, its
/// query with each value withheld but one under a name that names no secret, what its
/// `Accept` header held, and the status it was answered with or that it was closed
/// unanswered.
pub(super) fn heard(tls: bool, asked: &Asked) -> String {
    let scheme = if tls { "https" } else { "http" };
    let host = asked.host.as_deref().unwrap_or(NAMELESS);
    let address = without_credentials(&format!("{scheme}://{host}{}", asked.path));
    let query: Vec<String> = asked
        .query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| match pair.split_once('=') {
            Some((name, _)) if is_secret(name) => format!("{name}={WITHHELD}"),
            Some(_) => pair.to_owned(),
            None => WITHHELD.to_owned(),
        })
        .collect();
    let query = if query.is_empty() {
        String::new()
    } else {
        format!("?{}", query.join("&"))
    };
    let accept = asked.accept.as_deref().map_or_else(
        || "no Accept".to_owned(),
        |accept| format!("Accept {accept}"),
    );
    let answered = asked.status.map_or_else(
        || "closed unanswered, as a host it does not answer".to_owned(),
        |status| format!("answered {status}"),
    );
    format!("{} {address}{query}, {accept}, {answered}", asked.method)
}

/// Each of `mine` by the port it is reached on, a host named more than once on a port
/// kept once.
fn by_port<'a>(mine: &[&'a Stood]) -> BTreeMap<u16, Vec<&'a Stood>> {
    let mut ports: BTreeMap<u16, Vec<&Stood>> = BTreeMap::new();
    for one in mine {
        let sharing = ports.entry(one.stand_in.port).or_default();
        if !sharing
            .iter()
            .any(|kept| kept.host.eq_ignore_ascii_case(&one.host))
        {
            sharing.push(one);
        }
    }
    ports
}

/// What `one`'s stand-in answers as its host.
fn host(one: &Stood) -> Host {
    Host {
        headers: one.stand_in.headers.clone().into_iter().collect(),
        answers: one.stand_in.answers.iter().map(said).collect(),
    }
}

/// Why a run fails where the authority its TLS stand-ins answer under could not be made.
fn unmade(why: impl std::fmt::Display) -> String {
    format!("no authority could be made for the run: {why}")
}

/// `answer` as a stand-in answers it.
fn said(answer: &lemonfiber_plugin::standing_in::Answer) -> Said {
    Said {
        method: answer.method.clone(),
        path: answer.path.clone(),
        query: answer
            .asked_with()
            .map(|(name, value)| (name.to_owned(), value.to_owned())),
        status: answer.status,
        body: answer
            .body
            .as_ref()
            .map(|json| Body::Json(json.to_string()))
            .or_else(|| answer.text.clone().map(Body::Text)),
    }
}

#[cfg(test)]
mod tests;
