//! Which release of each service its files are of, noted in an archive, so data a newer release
//! wrote is never put under an older one, which may not be able to read it.
//!
//! What brought a service is what orders its releases: the version of the plugin, or of
//! lemonfiber where the stack it carries runs it. An image's own name is for people and is
//! never compared.

use serde::{Deserialize, Serialize};

use crate::app::dating::noting;
use crate::app::Ctx;
use crate::stack::Source;
use crate::version::Version;

/// The release of one service.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[schemars(rename = "BackupRelease")]
pub struct Release {
    /// The service.
    pub service: String,
    /// What its image calls the release.
    pub called: String,
    /// The digest that fixes what runs, where one does.
    pub digest: Option<String>,
    /// The plugin that brought it, or nothing where the stack did.
    pub plugin: Option<String>,
    /// The version of what brought it, or nothing where the operator's own stack did.
    pub version: Option<String>,
}

/// That a service's files are of another release than the one that is to read them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "RestoreCrossing")]
pub struct Crossing {
    /// The release the files are of, as its image calls it, where the archive says.
    pub was: Option<String>,
    /// The release that is to read them, where it is known.
    pub now: Option<String>,
    /// Whether the files are of the earlier of the two. Where not, which is the earlier cannot
    /// be told.
    pub is_older: bool,
}

/// How a service's files stand to the release that is to read them.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Standing<'a> {
    /// They are of that release.
    Same,
    /// They are of another, no later one as far as can be told.
    Crosses(Crossing),
    /// They are of a later one: the first of the two is theirs.
    Newer(&'a Release, &'a Release),
}

/// The release of every service this machine runs: of one a plugin took over from the stack, the
/// plugin's, whatever the stack it was carried in still declares. Nothing where what is installed
/// cannot be read, since none of them can be told then.
pub(crate) fn running(ctx: &Ctx) -> Vec<Release> {
    let Ok(register) = crate::app::plugins::read(ctx) else {
        return Vec::new();
    };
    let carried = !matches!(ctx.stack, Source::External(_));
    let stack = ctx.stack.checked_manifest(ctx.today()).ok();
    let taken_over: Vec<&str> = register
        .installed()
        .iter()
        .flat_map(|plugin| &plugin.services)
        .flat_map(|placed| [Some(placed.service.as_str()), placed.replaces.as_deref()])
        .flatten()
        .collect();
    let own = stack
        .into_iter()
        .flat_map(|manifest| manifest.services)
        .filter(|service| !taken_over.contains(&service.id.as_str()))
        .map(|service| Release {
            service: service.id,
            called: service.tag,
            digest: service.digest,
            plugin: None,
            version: carried.then(|| env!("CARGO_PKG_VERSION").to_owned()),
        });
    let brought = register.installed().iter().flat_map(|plugin| {
        plugin.services.iter().map(|placed| Release {
            service: placed.service.clone(),
            called: placed.tag.clone(),
            digest: Some(placed.digest.clone()),
            plugin: Some(plugin.plugin.clone()),
            version: Some(plugin.version.clone()),
        })
    });
    own.chain(brought).collect()
}

/// The release that wrote what each service of this machine holds: the one lemonfiber last
/// started on its data where that is written down, and else the one that is installed. Nothing
/// where what is written down cannot be read, since none of them can be told then.
pub(crate) fn held(ctx: &Ctx) -> Vec<Release> {
    let Ok(mut started) = noting::noted(ctx) else {
        return Vec::new();
    };
    running(ctx)
        .into_iter()
        .map(|one| match started.remove(&one.service) {
            Some(last) => last.release(&one.service),
            None => one,
        })
        .collect()
}

/// How the files of `service` in an archive that notes `noted` stand to what `running` says
/// this machine runs.
pub(crate) fn standing<'a>(
    service: &str,
    noted: &'a [Release],
    running: &'a [Release],
) -> Standing<'a> {
    let of = |among: &'a [Release]| among.iter().find(|one| one.service == service);
    let crossing = |was: Option<&Release>, now: Option<&Release>, is_older| {
        Standing::Crosses(Crossing {
            was: was.map(|one| one.called.clone()),
            now: now.map(|one| one.called.clone()),
            is_older,
        })
    };
    let (Some(was), Some(now)) = (of(noted), of(running)) else {
        return crossing(of(noted), of(running), false);
    };
    if was.digest.is_some() && was.digest == now.digest {
        return Standing::Same;
    }
    let later = |one: &Release, other: &Release| {
        one.plugin == other.plugin
            && one
                .version
                .as_deref()
                .zip(other.version.as_deref())
                .is_some_and(|(one, other)| Version::is_newer(one, other))
    };
    if later(was, now) {
        return Standing::Newer(was, now);
    }
    crossing(Some(was), Some(now), later(now, was))
}

#[cfg(test)]
mod tests;
