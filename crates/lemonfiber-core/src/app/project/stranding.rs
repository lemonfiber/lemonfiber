//! The services whose own files belong to another user than the one they run as: said with
//! the commands that give them back, before a change of `PUID` or `PGID` and after a restore.
//!
//! Only a service that runs as that user from its first moment is named, since any other
//! hands its files over itself as it starts, and only where the engine leaves a file's owner
//! as it is. A directory is judged by its own owner alone: what is in it is the service's.

use std::path::Path;

use lemonfiber_manifest::container::UserMode;
use schemars::JsonSchema;
use serde::Serialize;

use super::super::Ctx;
use crate::plugin::adapting::owner;
use crate::plugin::user_of;
use crate::project::belonging::holders;

/// A service whose own files belong to another user than the one it runs as.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Stranded {
    /// The service.
    pub service: String,
    /// The user it runs as.
    pub uid: u32,
    /// The group it runs as.
    pub gid: u32,
    /// Each directory of its own another user owns.
    pub directories: Vec<String>,
    /// Each directory of its own whose owner could not be read.
    pub unread: Vec<String>,
    /// The commands that give them back to it, in the order they are typed in, which stop and
    /// start it where it runs; none where every such directory could not be read.
    pub commands: Vec<String>,
}

/// Each service among `services`, or among all where it is empty, whose own directories
/// belong to another user than `to`, which it runs as, or than the operator's ids where `to`
/// is nothing.
///
/// Reads the project and the owners from the disk, starts nothing and holds nothing.
pub(crate) async fn stranded(
    ctx: &Ctx,
    services: &[String],
    to: Option<(u32, u32)>,
) -> Vec<Stranded> {
    let (Some(directory), Some(to)) = (super::directory(ctx), to.or_else(|| super::operated(ctx)))
    else {
        return Vec::new();
    };
    if !ctx.environment.ownership_is_real() {
        return Vec::new();
    }
    let named = operators(ctx);
    let mut found: Vec<Stranded> = Vec::new();
    for (source, service) in holders(&super::held(ctx).unwrap_or_default()) {
        let asked = services.is_empty() || services.contains(&service);
        if !asked || !named.contains(&service) {
            continue;
        }
        let path = directory.join(source.strip_prefix("./").unwrap_or(&source));
        let Some(owned) = theirs(ctx, &path, to.0).await else {
            continue;
        };
        if !found.iter().any(|one| one.service == service) {
            found.push(Stranded {
                service: service.clone(),
                uid: to.0,
                gid: to.1,
                directories: Vec::new(),
                unread: Vec::new(),
                commands: Vec::new(),
            });
        }
        for one in found.iter_mut().filter(|one| one.service == service) {
            let kept = if owned {
                &mut one.directories
            } else {
                &mut one.unread
            };
            kept.push(path.display().to_string());
        }
    }
    let running = running(ctx, &found).await;
    for one in &mut found {
        one.commands = commands(std::slice::from_ref(one), &running, &[]);
    }
    found
}

/// Whether `path` is another user's than `uid`, as `true`, or its owner cannot be read, as
/// `false`; nothing where it is `uid`'s or is not there.
async fn theirs(ctx: &Ctx, path: &Path, uid: u32) -> Option<bool> {
    if std::fs::symlink_metadata(path).is_err_and(|why| why.kind() == std::io::ErrorKind::NotFound)
    {
        return None;
    }
    let owner = ctx.seams.filesystem.ownership(path).await;
    owner.map_or(Some(false), |owner| (owner.uid != uid).then_some(true))
}

/// Every service, the stack's and each installed plugin's, that runs as the operator's ids
/// from its first moment.
fn operators(ctx: &Ctx) -> Vec<String> {
    let stack = ctx.stack.checked_manifest(ctx.today()).ok();
    let register = crate::app::plugins::read_or_empty(ctx);
    let own = stack
        .iter()
        .flat_map(|manifest| crate::project::written(manifest, register.installed()))
        .filter(|service| {
            UserMode::of(service.user_mode.as_ref(), false, service.posture) == UserMode::Uid
        })
        .map(|service| service.id.clone());
    let brought = register
        .installed()
        .iter()
        .flat_map(|plugin| &plugin.services)
        .filter(|placed| placed.speaks.is_empty() && user_of(placed) == UserMode::Uid)
        .map(|placed| placed.service.clone());
    own.chain(brought).collect()
}

/// Each service running now, where one of `found` could; none where the engine lists none.
async fn running(ctx: &Ctx, found: &[Stranded]) -> Vec<String> {
    if found.is_empty() {
        return Vec::new();
    }
    crate::settings::restarting::listed(ctx).await
}

/// The commands that give each directory of `stranded` to the user its service runs as:
/// those of `running` stopped, the owners changed without following a link, `then`, and
/// those started again; nothing where there is no directory to give.
pub(crate) fn commands(stranded: &[Stranded], running: &[String], then: &[String]) -> Vec<String> {
    let given = stranded.iter().filter(|one| !one.directories.is_empty());
    let Some(first) = given.clone().next() else {
        return Vec::new();
    };
    let mut chown = format!("sudo chown -hR {}:{}", first.uid, first.gid);
    let mut services = String::new();
    for one in given {
        for path in &one.directories {
            chown.push(' ');
            chown.push_str(&crate::shell::posix(path));
        }
        if running.contains(&one.service) {
            services.push_str(" --service ");
            services.push_str(&one.service);
        }
    }
    let around =
        |verb: &str| (!services.is_empty()).then(|| format!("lemonfiber {verb}{services}"));
    around("down")
        .into_iter()
        .chain([chown])
        .chain(then.iter().cloned())
        .chain(around("up"))
        .collect()
}

/// What lemonfiber can no longer do once `stranded` belongs to another user than the one it
/// runs as, which owns the stack: nothing where that is root, who reads every file, or where
/// it keeps nothing of its own in any of those directories.
fn locked_out(ctx: &Ctx, stranded: &[Stranded]) -> Option<String> {
    let mine = owner(&super::directory(ctx)?)?.0;
    let kept: Vec<&str> = stranded
        .iter()
        .filter(|one| ![0, one.uid].contains(&mine))
        .filter(|one| {
            let mut directories = one.directories.iter().map(Path::new);
            directories.any(|path| super::giving::keeps_in(ctx, path))
        })
        .map(|one| one.service.as_str())
        .collect();
    (!kept.is_empty()).then(|| {
        format!(
            ". lemonfiber itself runs as {mine} and keeps files only their owner reads in the \
             directories of {}: it can neither read nor renew them once they are another \
             user's, so leave these ids at {mine} unless lemonfiber runs as root",
            kept.join(", ")
        )
    })
}

/// What changing `key` to `value` leaves each service that starts as that user with, and
/// the commands that let it read its files again: those to type instead of agreeing, or,
/// where the change is `made`, those still to type; nothing where it strands none.
pub(crate) async fn changing(ctx: &Ctx, key: &str, value: &str, made: bool) -> Option<String> {
    if ![crate::config::PUID_KEY, crate::config::PGID_KEY].contains(&key) {
        return None;
    }
    let to = super::giving::operated_with(ctx, Some((key, value)))?;
    let stranded = stranded(ctx, &[], Some(to)).await;
    let setting = format!(
        "lemonfiber config set {key} {} --confirm",
        crate::shell::posix(value)
    );
    let then = if made { Vec::new() } else { vec![setting] };
    let typed = commands(&stranded, &running(ctx, &stranded).await, &then);
    if typed.is_empty() {
        return None;
    }
    let named: Vec<&str> = stranded.iter().map(|one| one.service.as_str()).collect();
    let (named, (uid, gid), typed) = (named.join(", "), to, typed.join("; "));
    let how = if made {
        "Type these in order"
    } else {
        "Rather than agreeing now, type these in order, which makes the change too"
    };
    Some(format!(
        "These services start as {uid}:{gid} over files another user owns, and cannot read them: \
         {named}. {how}: {typed}. They change the owner of those services' own directories, and \
         of nothing in your library{}",
        locked_out(ctx, &stranded).unwrap_or_default()
    ))
}

#[cfg(test)]
mod tests;
