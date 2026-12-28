//! Which actions this machine is not set up for, and why.

use serde::Serialize;

use crate::app::Ctx;

/// An action a surface offers only where the machine is set up for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Unserved {
    /// Playing a title in a browser.
    Play,
    /// Inviting somebody.
    Invite,
}

impl Unserved {
    /// The action it is, by name.
    #[must_use]
    pub const fn action(self) -> &'static str {
        match self {
            Self::Play => "play",
            Self::Invite => "invite",
        }
    }
}

/// An action this machine is not set up for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Unready {
    /// Which it is.
    pub action: Unserved,
    /// Why, as the operator is told it.
    pub said: String,
}

/// Every action this machine is not set up for.
pub(crate) async fn unready(ctx: &Ctx) -> Vec<Unready> {
    let playing = crate::screening::lacking(ctx).await.map(|lacking| Unready {
        action: Unserved::Play,
        said: lacking.said().to_owned(),
    });
    let inviting = ctx
        .stack
        .checked_manifest(ctx.today())
        .ok()
        .and_then(|manifest| crate::app::invite::itself::said(ctx, &manifest))
        .map(|said| Unready {
            action: Unserved::Invite,
            said,
        });
    playing.into_iter().chain(inviting).collect()
}
