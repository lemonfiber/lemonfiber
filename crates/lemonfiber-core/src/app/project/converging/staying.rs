//! What a start leaves as it is, and what it does not name, where the files a service keeps in a
//! volume nobody named could not be carried over.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::taking_away::hosts;
use super::{Wanted, overlays, reached, read, running, severed};
use crate::app::Ctx;
use crate::model::{LeftOut, Uncarried, Wanted as Wanting};
use crate::ports::docker::Container;
use crate::stack::compose;

/// `command`, where it is a start, naming each service it starts but those left out, none of
/// which one it names needs; any other command as it is.
pub(crate) fn without(ctx: &Ctx, command: &[String]) -> Vec<String> {
    let absent = ctx.carrying.absent();
    let Some(named) = compose::started(command).filter(|_| !absent.is_empty()) else {
        return command.to_vec();
    };
    let wanted = read(ctx);
    let documents: Vec<String> = crate::app::project::directory(ctx)
        .and_then(|at| std::fs::read_to_string(at.join(crate::project::FILE)).ok())
        .into_iter()
        .chain(overlays(ctx))
        .collect();
    let on = compose::profiles(command);
    let active: BTreeSet<String> =
        documents
            .iter()
            .rev()
            .fold(BTreeSet::new(), |mut active, text| {
                let own = crate::project::document::declared(text);
                active.retain(|service| !own.contains(service));
                active.extend(crate::project::document::active(text, &on));
                active
            });
    let starting: Vec<String> = reached(&wanted, named)
        .into_iter()
        .filter(|service| active.contains(*service) || named.iter().any(|one| one == service))
        .filter(|service| !absent.contains(*service))
        .map(str::to_owned)
        .collect();
    compose::naming(command, &starting)
}

/// Each of `services`, whose containers are to be created again, but those whose containers
/// stay since what they keep in volumes nobody named could not be carried over, each said.
pub(in crate::app::project) async fn movable(ctx: &Ctx, services: Vec<String>) -> Vec<String> {
    if services.is_empty() {
        return services;
    }
    let staying = carried(ctx, &services, &[]).await;
    let (left, movable): (Vec<String>, Vec<String>) = services
        .into_iter()
        .partition(|service| staying.contains(service));
    for service in &left {
        ctx.narrator.say(&left_as_it_is(service)).await;
    }
    movable
}

/// What is said of `service`, whose container is not created again.
fn left_as_it_is(service: &str) -> String {
    format!(
        "{service} is not created again: files in a Docker volume without a name could not be \
         copied out of it first. lemonfiber up says why"
    )
}

/// Carry over what the containers of `going`, and those that are gone of `starting`, kept in
/// volumes nobody named: into what the project as written mounts there, or into the service's
/// own tree where the image it names makes no volume there. One that can be given no place, and
/// one whose container is gone and whose project mounts nothing where its files were, is
/// refused.
pub(super) async fn copied(
    ctx: &Ctx,
    wanted: &BTreeMap<String, Wanted>,
    (going, starting): (&[String], &[String]),
) -> crate::model::CarriedOver {
    let containers = match ctx.seams.engine.list(&ctx.settings.project).await {
        Ok(listed) => listed,
        Err(failure) => return crate::app::project::carrying::unasked(going, &failure),
    };
    let has_none = |service: &&String| !containers.iter().any(|one| one.service == **service);
    let gone: Vec<String> = starting.iter().filter(has_none).cloned().collect();
    let mut homes: BTreeMap<&str, Vec<crate::app::project::Mounting>> = BTreeMap::new();
    let mut refused: Vec<Uncarried> = Vec::new();
    for service in going {
        let own = crate::app::project::mounted(ctx, service);
        let image = wanted.get(service).and_then(|one| one.image.as_deref());
        let handed = ctx.seams.engine_volumes.declared(image.unwrap_or_default());
        let mut handed = handed.await.unwrap_or_default();
        let theirs = crate::app::project::operators(ctx, service).into_iter();
        handed.extend(theirs.map(|one| one.at.into()));
        match crate::app::project::homes(ctx, service, (own, &handed)).await {
            Ok(own) => {
                homes.insert(service, own);
            }
            Err(why) => refused.push(why),
        }
    }
    let mounts = |service: &str| {
        let own = homes.get(service).cloned();
        own.unwrap_or_else(|| crate::app::project::mounted(ctx, service))
    };
    let placed = |service: &str| {
        let theirs = crate::app::project::operators(ctx, service);
        [mounts(service), theirs].concat()
    };
    let has_a_place = |service: &&String| !refused.iter().any(|one| one.service == **service);
    let unseen: Vec<String> = gone.iter().filter(has_a_place).cloned().collect();
    let unseen = crate::app::project::unplaced(ctx, &unseen, &[], &placed).await;
    refused.extend(unseen);
    let left = |services: &[String]| -> Vec<String> {
        let mut left = services.to_vec();
        left.retain(|service| !refused.iter().any(|one| one.service == *service));
        left
    };
    let sets = (&*left(going), &*left(starting));
    let mut over = crate::app::project::carried_over(ctx, sets, &mounts).await;
    for one in &mut over.carried {
        let read = crate::app::project::mounted(ctx, &one.service);
        one.unread = !read.iter().any(|own| Path::new(&one.to) == own.from);
    }
    for one in refused.iter().filter(|one| gone.contains(&one.service)) {
        ctx.carrying.left_out(&one.service);
    }
    over.uncarried.extend(refused);
    over
}

/// [`copied`], and what it came to on record: each service whose files could not be, and each
/// whose network one of them that ran is inside, whose containers stay as they are.
pub(super) async fn carried(ctx: &Ctx, going: &[String], starting: &[String]) -> BTreeSet<String> {
    let wanted = read(ctx);
    let listed = ctx.seams.engine.list(&ctx.settings.project).await;
    let before = listed.unwrap_or_default();
    let mut over = copied(ctx, &wanted, (going, starting)).await;
    let reached = [going, starting].concat();
    match crate::app::project::sparing::empty(ctx, &reached) {
        Ok(empty) => over.adrift = crate::app::project::adrift(ctx, &empty).await,
        Err(why) => {
            let unread = "which directories people put things in are empty yet could not be read";
            ctx.narrator
                .say(&format!("{unread}: {}", why.summary))
                .await;
        }
    }
    let refused = std::mem::take(&mut over.uncarried);
    let staying = Staying::of(&wanted, (going, &before), &refused, ctx.carrying.absent());
    for service in &staying.absent {
        ctx.carrying.left_out(service);
    }
    over.left_out = staying.left_out(refused);
    if let Err(why) = crate::app::project::left_out::noted(ctx, &reached, &over.left_out).await {
        ctx.narrator.say(&unnoted(&why.summary)).await;
    }
    ctx.carrying.noted(over);
    staying.kept
}

/// What is said where what a start left out could not be written down, for `why`.
fn unnoted(why: &str) -> String {
    format!("what this start left out is not on record, so status will not name it: {why}")
}

/// What stays as it is, and what no start names, where the files of some services could not be
/// carried over.
#[derive(Debug, Default)]
struct Staying {
    /// Each service whose container is not taken away.
    kept: BTreeSet<String>,
    /// Each service no start names: one that has no container or cannot be started any more,
    /// and one that needs such a service.
    absent: BTreeSet<String>,
    /// Each service beside those refused that waits, with whether it keeps its container and
    /// what it waits for.
    beside: Vec<LeftOut>,
}

impl Staying {
    /// What stays of `wanted` over `refused`, where the containers of `going`, among those
    /// `before`, were to be created again and no start names any of `absent` already.
    ///
    /// A container that runs keeps the one whose network it runs inside. One that is stopped
    /// does not, and cannot be started again once that one is gone.
    fn of(
        wanted: &BTreeMap<String, Wanted>,
        (going, before): (&[String], &[Container]),
        refused: &[Uncarried],
        absent: BTreeSet<String>,
    ) -> Self {
        let mut staying = Self {
            absent,
            ..Self::default()
        };
        if refused.is_empty() {
            return staying;
        }
        let own = |service: &str| before.iter().find(|one| one.service == service);
        let runs = |service: &str| own(service).is_some_and(running);
        let (ran, off): (Vec<&str>, Vec<&str>) = refused
            .iter()
            .map(|one| one.service.as_str())
            .partition(|service| runs(service));
        staying.kept.extend(off.iter().map(|one| (*one).to_owned()));
        for service in ran {
            staying.keeps(wanted, going, service, |host| Wanting::Within {
                service: host.to_owned(),
            });
        }
        for service in off {
            let goes = hosts(wanted, service)
                .iter()
                .any(|host| going.contains(host) && !staying.kept.contains(host));
            if goes || own(service).is_some_and(|own| severed::unhoused(own, before)) {
                staying.absent.insert(service.to_owned());
            }
        }
        while let Some((service, needed)) = wanted.iter().find_map(|(service, one)| {
            let mut needs = one.inside.iter().chain(&one.depends);
            let needed = needs.find(|needed| staying.absent.contains(*needed))?;
            (!staying.absent.contains(service)).then_some((service, needed))
        }) {
            staying.absent.insert(service.clone());
            if refused.iter().any(|one| one.service == *service)
                || (runs(service) && !going.contains(service))
            {
                continue;
            }
            let host = wanted.get(service).and_then(|one| one.inside.as_ref());
            staying.beside.push(LeftOut {
                service: service.clone(),
                runs_on: runs(service),
                wants: if host == Some(needed) {
                    Wanting::Service {
                        service: needed.clone(),
                    }
                } else {
                    Wanting::Beside {
                        service: needed.clone(),
                    }
                },
            });
            if runs(service) {
                staying.keeps(wanted, going, service, |inside| Wanting::Beside {
                    service: inside.to_owned(),
                });
            }
        }
        staying
    }

    /// Keep the container of `service`, which runs, and of each it runs inside the network of:
    /// each of those among `going` waits as `waiting` says of `service`.
    fn keeps(
        &mut self,
        wanted: &BTreeMap<String, Wanted>,
        going: &[String],
        service: &str,
        waiting: impl Fn(&str) -> Wanting,
    ) {
        self.kept.insert(service.to_owned());
        for host in hosts(wanted, service) {
            if self.kept.insert(host.clone()) && going.contains(&host) {
                self.beside.push(LeftOut {
                    service: host,
                    runs_on: true,
                    wants: waiting(service),
                });
            }
        }
    }

    /// Each of `refused`, then each service that waits beside them.
    fn left_out(&self, refused: Vec<Uncarried>) -> Vec<LeftOut> {
        let refused: Vec<LeftOut> = refused
            .into_iter()
            .map(|one| LeftOut {
                runs_on: !self.absent.contains(&one.service),
                service: one.service,
                wants: Wanting::Files {
                    why: one.why,
                    remedy: one.remedy,
                },
            })
            .collect();
        let named = |service: &str| refused.iter().any(|one| one.service == service);
        let beside = self.beside.iter().filter(|one| !named(&one.service));
        let beside: Vec<LeftOut> = beside.cloned().collect();
        [refused, beside].concat()
    }
}
