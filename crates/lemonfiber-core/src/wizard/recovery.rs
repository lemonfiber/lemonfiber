//! Picking a setup back up after it stopped.
//!
//! An interrupted apply wrote something, and what it wrote is the operator's to keep,
//! undo, or forget — so the ways out are modelled rather than decided for them.

use super::{Change, Journal, Kind, Phase, Progress, Undo};

/// What a later run makes of the setup it finds — the whole lifecycle, read from
/// the world rather than trusted from a file.
///
/// Two of these are inferred rather than stored. No saved progress at all is
/// `Absent`; a saved progress still marked applying is `FailedApply`, because the
/// only thing that writes the applying marker is a live apply, so finding it
/// persisted means that apply stopped before it finished. Every other state is
/// its marker read straight back.
///
/// A surface must consult this before it decides whether to offer setup or resume
/// a run: `FailedApply` takes precedence over both. An interrupted apply that got
/// as far as writing configuration looks "already configured" to a naive check,
/// and its half-written state must be recovered rather than mistaken for a
/// finished one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// No setup has been started; the wizard is offered.
    Absent,
    /// Setup is part-answered and resumable.
    InProgress,
    /// Answers are complete and awaiting confirmation.
    Reviewing,
    /// Setup finished and configuration is on disk.
    Applied,
    /// An apply was interrupted and must be recovered before setup goes on.
    FailedApply,
}

impl Status {
    /// Classify the setup a run finds from its saved progress, if any.
    ///
    /// No progress read back is `Absent`. A saved applying marker is the
    /// interrupted case, surfaced as `FailedApply` for deliberate recovery rather
    /// than resumed as if nothing had gone wrong.
    #[must_use]
    pub const fn of(progress: Option<&Progress>) -> Self {
        match progress {
            None => Self::Absent,
            Some(progress) => match progress.phase {
                Phase::InProgress => Self::InProgress,
                Phase::Reviewing => Self::Reviewing,
                Phase::Applying => Self::FailedApply,
                Phase::Applied => Self::Applied,
            },
        }
    }

    /// Whether this is a setup to pick up where it was left.
    ///
    /// The question every surface asks first, and asks before it asks whether the
    /// machine is configured: an apply that stopped part-way has written settings
    /// that the configured-yet check reads as a finished install, so a run that
    /// asked in the other order would offer reconfiguration for a stack that is
    /// half written.
    #[must_use]
    pub const fn unfinished(self) -> bool {
        matches!(self, Self::InProgress | Self::Reviewing | Self::FailedApply)
    }
}

/// What to do about an interrupted apply, once one is found.
///
/// The three exits the setup wizard promises for its one dangerous state: keep
/// going, walk it back, or drop it entirely. A surface offers these; [`Recovery`]
/// turns the chosen one into the work it means.
///
/// Read back as well as built, because the surface offering them may not be in this
/// process: a browser sends the one the operator picked by the name it is written
/// under here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Choice {
    /// Carry on from where apply stopped, keeping what was already written.
    Resume,
    /// Undo what was written and return to the reviewed answers, ready to apply
    /// again.
    RollBack,
    /// Undo what was written and discard the answers too, back to a clean slate.
    StartOver,
}

/// The recovery offered for an interrupted apply: what it wrote, and what each
/// choice does about it.
///
/// Built from the change journal — the record of what apply managed to write
/// before it stopped — so the operator is shown the real partial state, not a
/// guess, and a reversal touches exactly what was recorded. Only recorded changes
/// can be reversed: whatever apply writes and wants undone, it must journal.
#[derive(Debug)]
pub struct Recovery<'a> {
    written: &'a Journal,
}

impl<'a> Recovery<'a> {
    /// The recovery for an apply that stopped after writing what `written` holds.
    #[must_use]
    pub const fn of(written: &'a Journal) -> Self {
        Self { written }
    }

    /// What the interrupted apply wrote, in the order it wrote it — the partial
    /// state to report before a choice is offered.
    #[must_use]
    pub fn written(&self) -> &[Change] {
        self.written.changes()
    }

    /// The concrete work a choice resolves to, for a surface to carry out.
    ///
    /// Both walking back and starting over reverse what was written — the one
    /// difference is whether the answers survive, so neither leaves the partial
    /// apply stranded on disk. The reversal is computed here, so the whole of it
    /// stays testable without a service or a disk.
    #[must_use]
    pub fn resolve(&self, choice: Choice) -> Resolution {
        match choice {
            Choice::Resume => Resolution::Resume,
            Choice::RollBack => Resolution::RollBack(self.written.rewind()),
            Choice::StartOver => Resolution::StartOver(self.written.rewind()),
        }
    }
}

/// A change an interrupted apply wrote, said plainly enough to recognise.
///
/// What an operator is shown before they choose. Written from the journal's own
/// vocabulary rather than from the file it landed in, because the choice is about
/// what was done and not about where it went — and the same sentence has to read
/// on a terminal and in a browser.
#[must_use]
pub fn described(change: &Change) -> String {
    match &change.kind {
        Kind::Set { key, .. } => format!("the setting {key}"),
        Kind::Made { path } => format!("the directory {path}"),
        Kind::Moved { from, .. } => format!("the move of {from}"),
        Kind::Renamed { from, to } => format!("the move of the setting {from} to {to}"),
        Kind::Copied { volume, .. } => format!("the copy of the volume {volume}"),
        // Written by a plugin's install rather than a first run, and named for the same
        // reason the service's own field below is.
        Kind::Region { owner, path, .. } => format!("{owner}'s region in {path}"),
        Kind::Rewritten { path, .. } | Kind::Seeded { path, .. } => format!("the file {path}"),
        Kind::Pinned { current, .. } | Kind::Updated { current, .. } => {
            format!("the move to {current}")
        }
        Kind::Created { resource, .. } => format!("a {resource}"),
        // Not something a first run writes — a repair does — but the journal is
        // shared, so an interrupted setup could find one a repair left. Named the
        // same way, so what would be undone reads alike either way.
        Kind::Configured {
            resource, field, ..
        } => format!("a {resource}'s {field}"),
        // Not something a first run writes either, and named for the same reason.
        Kind::KeyMinted { name, .. } | Kind::KeyCollected { name, .. } => format!("the key {name}"),
        Kind::KeyRevoked { name, .. } => format!("the revoke of the key {name}"),
        Kind::DeviceKeyRegistered { name, .. } => format!("the device key {name}"),
        Kind::DeviceKeyRevoked { name } => format!("the revoke of the device key {name}"),
        Kind::PushEndpointRegistered { name } => format!("the push endpoint {name}"),
        Kind::PushEndpointRemoved { name } => format!("the removal of the push endpoint {name}"),
        Kind::DeviceApproved { member } => format!("the device {member} let in"),
        Kind::DeviceKeyMetadataImported { serial } => {
            format!("the authenticator metadata numbered {serial}")
        }
        Kind::Setting { name, .. } => format!("the setting {name}"),
        Kind::Secret { name, .. } => format!("the secret {name}"),
        Kind::Granted { plugin, grant, .. } => grant.reaching().map_or_else(
            || format!("{plugin}'s grant of {}", grant.credential),
            |service| format!("whether {service} of {plugin} may reach lemonfiber"),
        ),
        Kind::Overlaid { path, .. } => format!("the overlay {path}"),
        Kind::Certified { service, .. } => format!("the internal certificate of {service}"),
        Kind::Repinned { .. } => crate::companion::PINNED.to_owned(),
        Kind::Ran { service, .. } => format!("the stop or start of {service}"),
        Kind::Restarted { service } => format!("the restart of {service}"),
        Kind::RoutedOut { service, .. } => {
            format!("the way out of the machine handed to {service}")
        }
        Kind::MovedInPlace { service, .. } => format!("the move of {service} onto its plugin"),
        Kind::QualitySynced { curator, .. } => format!("the quality sync of {curator}"),
        Kind::Unqueued { .. } => "the drop of a stuck download".to_owned(),
        Kind::Cleaned { path, .. } => format!("the deletion of {path} by library cleanup"),
        Kind::Asked { kept, .. } => format!("the ask {kept}"),
        Kind::Deleted { files } => format!("the deletion of the files of {}", files.title),
    }
}

/// The work a [`Choice`] resolves to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolution {
    /// Continue the apply, keeping every write already made.
    Resume,
    /// Reverse the recorded writes, most recent first, keeping the answers so the
    /// apply can be reviewed and run again.
    RollBack(Vec<Undo>),
    /// Reverse the recorded writes, then discard the saved progress and journal —
    /// nothing of this attempt left behind.
    StartOver(Vec<Undo>),
}
