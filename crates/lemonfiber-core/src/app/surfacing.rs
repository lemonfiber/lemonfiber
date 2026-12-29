//! What a surface asks of the core for itself, where each goes, and what each
//! answers under the kind the contract publishes for it.

use serde::Serialize;

use super::dashboarding::{self, Owes};
use super::exporting::Exported;
use super::standing::StackStanding;
use super::{routed, standing, Ctx, Outcome, Surfacing};
pub use crate::automations::metrics_query::Queried;
use crate::dashboard::Snapshot;
use crate::error::Problem;
use crate::model::kind::{self, Kind};
use crate::model::{Envelope, Octets};
use crate::notify::events::Heard;
use crate::screening::Untuned;

/// What a surface asked of the core for itself answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// What the web API composes its routes and its answers from.
    Standing(StackStanding),
    /// Which service told of an event it posted.
    Heard(Heard),
    /// How many live streams whose passes lapsed were closed.
    Untuned(Untuned),
    /// Where what the log viewer showed was written.
    Exported(Exported),
    /// The dashboard as it was gathered.
    Dashboard(Box<Snapshot>),
    /// Bytes handed over as they are, which no envelope holds.
    Octets(Octets),
    /// A query of the metrics store, answered as Prometheus' HTTP API answers one.
    Queried(Queried),
}

impl Answer {
    /// The kind this answer is published under.
    #[must_use]
    pub const fn kind(&self) -> Kind {
        match self {
            Self::Standing(_) => kind::STANDING,
            Self::Heard(_) => kind::NOTIFY_HEARD,
            Self::Untuned(_) => kind::UNTUNED,
            Self::Exported(_) => kind::LOGS_EXPORTED,
            Self::Dashboard(_) => kind::DASHBOARD,
            Self::Octets(octets) => octets.kind(),
            Self::Queried(queried) => queried.octets.kind(),
        }
    }

    /// The shape of each answer, under its kind.
    pub fn schemas(each: &mut impl FnMut(Kind, schemars::Schema)) {
        each(
            kind::STANDING,
            schemars::schema_for!(Envelope<StackStanding>),
        );
        each(kind::NOTIFY_HEARD, schemars::schema_for!(Envelope<Heard>));
        each(kind::UNTUNED, schemars::schema_for!(Envelope<Untuned>));
        each(
            kind::LOGS_EXPORTED,
            schemars::schema_for!(Envelope<Exported>),
        );
        each(kind::DASHBOARD, schemars::schema_for!(Envelope<Snapshot>));
        Octets::schemas(each);
    }
}

impl Serialize for Answer {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Standing(standing) => standing.serialize(serializer),
            Self::Heard(heard) => heard.serialize(serializer),
            Self::Untuned(untuned) => untuned.serialize(serializer),
            Self::Exported(exported) => exported.serialize(serializer),
            Self::Dashboard(snapshot) => snapshot.serialize(serializer),
            Self::Octets(octets) => octets.serialize(serializer),
            Self::Queried(queried) => queried.serialize(serializer),
        }
    }
}

/// What the web surface asked for itself comes to.
///
/// # Errors
///
/// Whatever the read a stream polls answers with, and the refusal of an event whose key
/// no service was handed.
pub(super) async fn surfaced(ctx: &Ctx, asked: Surfacing) -> Result<Outcome, Box<Problem>> {
    let answer = match asked {
        Surfacing::Polled(polled) => return Box::pin(routed(polled.twin(), ctx)).await,
        Surfacing::Fetch(asked) => Answer::Octets(super::fetching::fetched(ctx, asked).await?),
        Surfacing::Export(asked) => Answer::Exported(super::exporting::exported(ctx, asked).await?),
        Surfacing::Gather { now } => Answer::Dashboard(Box::new(
            Box::pin(dashboarding::gathered(ctx, now, Owes::Alerts)).await,
        )),
        Surfacing::Glance { now } => Answer::Dashboard(Box::new(
            Box::pin(dashboarding::gathered(ctx, now, Owes::Nothing)).await,
        )),
        Surfacing::Standing => Answer::Standing(standing::standing(ctx)),
        Surfacing::Weighed => Answer::Standing(standing::weighed(ctx).await),
        Surfacing::Told(telling) => {
            Answer::Heard(crate::notify::events::heard_of(ctx, telling).await?)
        }
        Surfacing::Query(asked) => {
            Answer::Queried(crate::automations::metrics_query::answered(ctx, *asked).await?)
        }
        Surfacing::Untune => Answer::Untuned(crate::screening::untuned(ctx).await),
    };
    Ok(Outcome::Surfaced(answer))
}

#[cfg(test)]
mod tests;
