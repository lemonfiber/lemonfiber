//! What an archive is called, and which archives a scope has no more room for.

use std::path::Path;

use super::Taking;
use crate::archive::Archive;
use crate::backup::Scope;
use crate::instant::Instant;

/// The name that marks an archive's scope in its filename, so retention can tell a
/// whole-stack backup from a single service's without opening either.
fn scope_slug(scope: &Scope) -> String {
    match scope {
        Scope::WholeStack => "full".to_owned(),
        Scope::Service { name } => name.clone(),
        // Per project, so taking over two setups in turn does not leave the second
        // capture pruning the first — they protect different machines' worth of
        // configuration and neither is a spare copy of the other.
        Scope::Existing { project, .. } => format!("existing-{project}"),
    }
}

/// The filename a capture of `scope` taken at `stamp` is written under.
///
/// Carries the scope so retention keeps each kind of backup on its own count, and
/// the instant in whole seconds, which is legal in a name on every platform. Two
/// captures of the same scope within one second would name the same file; the
/// archive adapter refuses to overwrite one already there, so the collision
/// surfaces rather than silently replacing a backup.
pub(super) fn archive_name(scope: &Scope, stamp: Instant) -> String {
    format!("{}-{}-{}.tar.gz", crate::PRODUCT, scope_slug(scope), stamp)
}

/// The filename of a capture made before a restore, which may follow one of the same scope within
/// the same second: the first in `dir` that none has.
pub(super) fn free_name(dir: &Path, scope: &Scope, stamp: Instant) -> String {
    let first = archive_name(scope, stamp);
    let later = (2_u32..).map(|nth| {
        let slug = scope_slug(scope);
        format!("{}-{slug}-{stamp}-{nth}.tar.gz", crate::PRODUCT)
    });
    let mut names = std::iter::once(first.clone()).chain(later);
    names.find(|name| !dir.join(name).exists()).unwrap_or(first)
}

/// Prune the archives of this scope older than the retention count allows, oldest
/// first — but never the one just written.
///
/// Per scope, so a targeted single-service backup is never pruned merely because
/// later whole-stack ones are newer. Best-effort: the capture has already
/// succeeded, so a directory that cannot be listed leaves the pruning for next
/// time, and an archive that will not delete is left in place while the rest are
/// pruned. The archive just written is excluded whatever a skewed clock made its
/// recorded time, since keeping the freshest capture is the one thing retention
/// must not get wrong.
pub(super) async fn prune(
    dir: &Path,
    taking: Taking<'_>,
    scope: &Scope,
    fresh: &str,
    archive: &dyn Archive,
) -> Vec<String> {
    let mut removed = Vec::new();
    for name in surplus(dir, taking, scope, fresh, archive).await {
        if archive.remove(dir, &name).await.is_ok() {
            removed.push(name);
        }
    }
    removed
}

/// Which archives of this scope retention has no more room for, oldest first.
///
/// The deciding half of [`prune`], apart from the removing half so a rehearsal can
/// report what a capture would drop without dropping it. One reckoning rather than
/// two: a preview worked out separately would be a second opinion about what retention
/// keeps, and the one nobody runs is the one that goes wrong — here, by naming an
/// archive as safe that the next real capture deletes.
pub(super) async fn surplus(
    dir: &Path,
    taking: Taking<'_>,
    scope: &Scope,
    fresh: &str,
    archive: &dyn Archive,
) -> Vec<String> {
    let (Ok(existing), Ok(spared)) = (archive.existing(dir).await, super::spared::spared(dir))
    else {
        return Vec::new();
    };
    let prefix = format!("{}-{}-", crate::PRODUCT, scope_slug(scope));
    let mine: Vec<_> = existing
        .into_iter()
        .filter(|backup| backup.name.starts_with(&prefix) && !spared.contains(&backup.name))
        .filter(|backup| !taking.sparing.contains(&backup.name))
        .collect();
    taking
        .retention
        .prune(mine)
        .into_iter()
        .map(|old| old.name)
        .filter(|name| name != fresh)
        .collect()
}
