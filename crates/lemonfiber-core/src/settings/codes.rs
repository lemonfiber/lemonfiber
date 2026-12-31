//! The codes parts are claimed with, as the rules for waiting read them: a part whose claim
//! takes one runs only once it has been entered, or where somebody may hold the part.

use std::collections::BTreeMap;

use crate::app::Ctx;
use crate::plugin::Installed;

/// Whether `secret` is a code a part of `installed` is claimed with, by its name in the secret
/// store.
pub(super) fn is_code(installed: &[Installed], secret: &str) -> bool {
    installed.iter().any(|one| {
        one.declared.secrets.iter().any(|declared| {
            declared.lapses_s.is_some() && super::named(&one.plugin, &declared.id) == secret
        })
    })
}

/// How one code stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Code {
    /// The part it claims may be held: it is recorded so, by lemonfiber or by somebody else, or
    /// who holds it is to be asked again; and no proof owed it stopped it for being somebody
    /// else's.
    Settled,
    /// It was entered, and the seconds it holds have not passed.
    Entered,
    /// Neither: the part waits for it.
    Awaited,
}

/// Each code a part of what is installed is claimed with, by its name in the secret store.
#[derive(Debug, Default)]
pub(super) struct Codes(BTreeMap<String, Code>);

impl Codes {
    /// Every code of `installed` as the record of who holds each part and the secret store
    /// stand now.
    pub(super) fn of(ctx: &Ctx, installed: &[Installed]) -> Self {
        let takes_one = |one: &Installed| {
            one.declared
                .secrets
                .iter()
                .any(|secret| secret.lapses_s.is_some())
        };
        if !installed.iter().any(takes_one) {
            return Self::default();
        }
        let secrets = super::Stores::of(ctx).secrets;
        let now = ctx.seconds();
        let may_be_held = crate::seed::run::owning::may_be_held(ctx);
        let elsewhere = crate::seed::run::owning::elsewhere(ctx);
        let codes = installed.iter().flat_map(|one| {
            let secrets = &secrets;
            let marked = |secret: &str| {
                one.services
                    .iter()
                    .filter(|placed| one.codes(placed).contains(secret))
                    .any(|placed| one.marked.iter().any(|mark| mark.service == placed.service))
            };
            let codes = one.declared.secrets.iter().filter_map(|secret| {
                let lapses = u64::from(secret.lapses_s?);
                let name = super::named(&one.plugin, &secret.id);
                let entered = secrets.value(&name).is_some()
                    && secrets
                        .entered_at(&name)
                        .is_some_and(|at| now.saturating_sub(at) < lapses);
                let stopped = elsewhere(&secret.of) && marked(&secret.id);
                let stands = if may_be_held(&secret.of) && !stopped {
                    Code::Settled
                } else if entered {
                    Code::Entered
                } else {
                    Code::Awaited
                };
                Some((name, stands))
            });
            codes.collect::<Vec<_>>()
        });
        Self(codes.collect())
    }

    /// Whether nothing waits for the secret `name`: a code that is entered or whose part
    /// somebody holds, and any other secret where it is `kept`.
    pub(super) fn held(&self, name: &str, kept: impl FnOnce() -> bool) -> bool {
        self.0
            .get(name)
            .map_or_else(kept, |stands| *stands != Code::Awaited)
    }

    /// Whether `name` is a code whose part somebody holds.
    pub(super) fn settled(&self, name: &str) -> bool {
        self.0.get(name) == Some(&Code::Settled)
    }
}

#[cfg(test)]
mod tests;
