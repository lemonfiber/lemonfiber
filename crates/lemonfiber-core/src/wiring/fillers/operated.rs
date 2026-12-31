//! The operator's own server standing in the place of a service here.

use super::Fillers;

/// The operator's own server lemonfiber is connected to in a service's place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operated {
    /// The id it tells itself apart by.
    pub server: String,
    /// The name of the account lemonfiber made for itself there; nothing until it is let in.
    pub account: Option<String>,
}

impl Fillers {
    /// The same services, `service` standing for the server `operated` says, which runs any of
    /// the majors such a server is connected at rather than the one of the image here.
    #[must_use]
    pub(crate) fn with_operated(mut self, service: &str, operated: &Operated) -> Self {
        let asked = self.asks.iter_mut().flat_map(|ask| ask.fillers.iter_mut());
        for one in self.services.iter_mut().chain(asked) {
            if one.id == service {
                one.operated = Some(operated.clone());
                if let Some(own) = &one.own {
                    one.majors.clone_from(&own.majors);
                }
            }
        }
        self
    }
}
