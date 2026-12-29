//! What a surface says of a service that belongs to whoever comes to it first and that
//! lemonfiber does not hold.

use serde::Serialize;

use crate::error::Remedy;

/// A service the household reaches that belongs to whoever comes to it first, while
/// lemonfiber does not hold it for certain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Unowned {
    /// The service.
    pub service: String,
    /// What it is called.
    pub name: String,
    /// How it stands.
    pub standing: Ownerless,
    /// What is so, in one sentence.
    pub why: String,
    /// What to do about it, with the command that does it where there is one.
    pub remedy: Remedy,
}

/// How a service lemonfiber does not hold for certain stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Ownerless {
    /// Closed to the household until lemonfiber holds it.
    Closed,
    /// Open to the household, and it says itself that nobody owns it any more.
    Lost,
    /// Open to the household, and it does not take the key lemonfiber holds for it.
    Refused,
    /// Open to the household, and it does not say who owns it.
    Silent,
    /// Kept unmanaged by the operator, and it says itself that nobody owns it.
    Nobodys,
    /// Kept unmanaged by the operator, and it cannot say who owns it.
    Unguarded,
}

impl Unowned {
    /// `service`, called `name`, standing as `standing`.
    #[must_use]
    pub fn of(service: &str, name: &str, standing: Ownerless) -> Self {
        let remedy = Remedy::new(standing.remedy());
        Self {
            service: service.to_owned(),
            name: name.to_owned(),
            standing,
            why: standing.said(name),
            remedy: match standing.command() {
                Some(command) => remedy.with_detail(command),
                None => remedy,
            },
        }
    }
}

impl Ownerless {
    /// What is so of the service called `name`, in one sentence.
    fn said(self, name: &str) -> String {
        match self {
            Self::Closed => format!(
                "Nobody in the household can reach {name} yet: whoever signs in to it first \
                 becomes its owner, and lemonfiber does not hold it yet"
            ),
            Self::Lost => {
                format!("Nobody owns {name} any more, so whoever signs in first becomes its owner")
            }
            Self::Refused => format!(
                "{name} does not take the key lemonfiber holds for it: somebody else owns it, \
                 or its key was changed there"
            ),
            Self::Silent => format!("{name} does not say who owns it now"),
            Self::Nobodys => {
                format!("Nobody owns {name} yet. Whoever signs in first becomes its owner")
            }
            Self::Unguarded => format!(
                "lemonfiber does not guard who becomes the owner of {name}, which you keep \
                 unmanaged"
            ),
        }
    }

    /// What to do about it.
    const fn remedy(self) -> &'static str {
        match self {
            Self::Closed => {
                "Run the seed, which opens it once lemonfiber holds it, and do first what it \
                 says is in the way"
            }
            Self::Lost => {
                "Run the seed now, which closes it to the household, sets it up again and opens \
                 it"
            }
            Self::Refused => "Run the seed, and do what it says of it",
            Self::Silent => "Look at whether it runs, and run the seed once it answers",
            Self::Nobodys => "Sign in to it now, so that it is yours",
            Self::Unguarded => "Make sure that its owner is you",
        }
    }

    /// The command that goes with [`Self::remedy`], where there is one.
    const fn command(self) -> Option<&'static str> {
        match self {
            Self::Closed | Self::Lost | Self::Refused => Some("lemonfiber seed"),
            Self::Silent => Some("lemonfiber status"),
            Self::Nobodys | Self::Unguarded => None,
        }
    }
}

#[cfg(test)]
mod tests;
