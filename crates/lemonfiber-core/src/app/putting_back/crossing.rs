//! What a reversal gave and ended of what crosses to a plugin, said as every grant is.

use std::collections::BTreeSet;

use super::{Noted, Reversal};
use crate::plugin::Grant;

/// What letting a plugin reach the core again leaves to be done.
const KEYLESS: &str = "it may reach lemonfiber again, and the keys it used stopped working when \
                       that was ended: lemonfiber seed makes it new ones and connects it";

/// For each plugin of `given` let reach the core again, what connects it.
fn keyless<'a>(given: impl Iterator<Item = (&'a str, &'a Grant)>) -> Vec<Noted> {
    let plugins: BTreeSet<&str> = given
        .filter(|(_, grant)| grant.reaching().is_some())
        .map(|(plugin, _)| plugin)
        .collect();
    plugins
        .into_iter()
        .map(|plugin| Noted {
            target: plugin.to_owned(),
            because: KEYLESS.to_owned(),
        })
        .collect()
}

impl Reversal {
    /// This reversal, with every grant what it put back ended or gave again said in the
    /// shape every other grant is said in, and what a plugin let reach the core again still
    /// needs noted.
    #[must_use]
    pub(crate) fn crossing(self) -> Self {
        let regranted = |give: bool| {
            self.reversed
                .iter()
                .filter_map(move |undo| match &undo.action {
                    crate::journal::Action::Regrant {
                        plugin,
                        grant,
                        give: given,
                    } if *given == give => Some((plugin.as_str(), grant)),
                    _ => None,
                })
        };
        let ended = regranted(false)
            .map(|(plugin, grant)| crate::credential::Ended::of(plugin, grant))
            .collect();
        let given = regranted(true)
            .map(|(plugin, grant)| crate::credential::Granted::of(plugin, grant))
            .collect();
        let mut noted = self.noted.clone();
        noted.extend(keyless(regranted(true)));
        Self {
            noted,
            ended,
            given,
            ..self
        }
    }
}
