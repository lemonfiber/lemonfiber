//! The one action that reverses each kind of change.

use super::{Action, Change, Kind, Undo};
use crate::ports::service::AnnounceRule;

impl Action {
    /// Write `key` back to `value` where it still holds `wrote`.
    fn restore(key: &str, value: Option<&str>, wrote: &str) -> Self {
        Self::Restore {
            key: key.to_owned(),
            value: value.map(str::to_owned),
            wrote: wrote.to_owned(),
        }
    }

    /// Put the key now under `to` back under `from`.
    fn rename_back(from: &str, to: &str) -> Self {
        Self::RenameBack {
            from: from.to_owned(),
            to: to.to_owned(),
        }
    }

    /// Move what is now at `to` back to `from`.
    fn move_back(from: &str, to: &str) -> Self {
        Self::MoveBack {
            from: from.to_owned(),
            to: to.to_owned(),
        }
    }

    /// Remove the service's `resource` `id`.
    fn remove(resource: &str, id: &str) -> Self {
        Self::Remove {
            resource: resource.to_owned(),
            id: id.to_owned(),
        }
    }

    /// Ask a curator to grab the release fingerprinted `release` of its `kind` title
    /// `title` again.
    fn regrab(
        kind: crate::ports::media::TitleKind,
        title: &crate::ports::service::CuratorId,
        release: &str,
    ) -> Self {
        Self::Regrab {
            kind,
            title: title.clone(),
            release: release.to_owned(),
        }
    }

    /// Ask a curator to remove the `unit` it holds as `reference`, and take the ask kept as
    /// `kept` off the household list; nothing where it held some of it before, `whole`
    /// saying it held none.
    fn unask(unit: crate::collected::Unit, reference: &str, kept: &str, whole: bool) -> Self {
        Self::Unask {
            unit,
            reference: reference.to_owned(),
            kept: kept.to_owned(),
            whole,
        }
    }

    /// Leaves the title whose `files` were deleted as it is: nothing brings them back.
    fn undeleted(files: &crate::app::putting_back::Deleting) -> Self {
        Self::unask(files.unit, &files.reference, &files.title, false)
    }

    /// Put `field` of the service's `resource` `id` back to `value`.
    fn reconfigure(resource: &str, id: &str, field: &str, value: Option<&str>) -> Self {
        Self::Reconfigure {
            resource: resource.to_owned(),
            id: id.to_owned(),
            field: field.to_owned(),
            value: value.map(str::to_owned),
        }
    }

    /// Take `owner`'s region out of `path`, recorded under `key`, where it still holds what
    /// was written, its checksum `written`.
    fn withdraw(path: &str, key: &str, owner: &str, written: u32) -> Self {
        Self::Withdraw {
            path: path.to_owned(),
            key: key.to_owned(),
            owner: owner.to_owned(),
            written,
        }
    }

    /// Write `previous` back into `path`, where it still holds what was written, its
    /// checksum `written`.
    fn rewind(path: &str, previous: &str, written: u32) -> Self {
        Self::Rewind {
            path: path.to_owned(),
            previous: previous.to_owned(),
            written,
        }
    }

    /// Write the value the store holds of `plugin`'s `secret` back into `path`, where its
    /// line still holds the value written; `written` is the checksum of the file then.
    fn reseed(path: &str, plugin: &str, secret: &str, written: u32) -> Self {
        Self::Reseed {
            path: path.to_owned(),
            plugin: plugin.to_owned(),
            secret: secret.to_owned(),
            written,
        }
    }

    /// Start `service` where `running`, and stop it otherwise.
    fn run(service: &str, running: bool) -> Self {
        Self::Run {
            service: service.to_owned(),
            running,
        }
    }

    /// Leave `service`'s internal certificate as it is.
    fn unreplaced(service: &str) -> Self {
        Self::Unreplaced {
            service: service.to_owned(),
        }
    }

    /// Put `previous` back where this run moved it to `current`.
    fn repin(previous: &str, current: &str) -> Self {
        Self::Repin {
            previous: previous.to_owned(),
            current: current.to_owned(),
        }
    }

    /// Leave `service`'s way out of the machine as an apply handed it.
    fn unrouted(service: &str) -> Self {
        Self::Unrouted {
            service: service.to_owned(),
        }
    }

    /// Leave `curator` as a quality sync left it.
    fn unsynced(curator: &str) -> Self {
        Self::Unsynced {
            curator: curator.to_owned(),
        }
    }

    /// Keep the copy of `volume` made at `to`.
    fn keep_copy(volume: &str, to: &str) -> Self {
        Self::KeepCopy {
            volume: volume.to_owned(),
            to: to.to_owned(),
        }
    }

    /// Leave the device let in on `member`'s account as it is.
    fn let_in(member: &str) -> Self {
        Self::LetIn {
            member: member.to_owned(),
        }
    }

    /// Leave the guard that took `service`'s place on its plugin.
    fn unmoved(service: &str) -> Self {
        Self::Unmoved {
            service: service.to_owned(),
        }
    }

    /// Put the announce filter `id` back to `value`, where what is kept is what was `left`.
    fn refilter(id: &str, value: Option<&AnnounceRule>, left: Option<&AnnounceRule>) -> Self {
        Self::Refilter {
            id: id.to_owned(),
            value: value.cloned().map(Box::new),
            left: left.cloned().map(Box::new),
        }
    }

    /// Put the setting `name` back to `value`, where it holds what was `recorded`.
    fn resettle(name: &str, [value, recorded, filed]: [Option<&str>; 3]) -> Self {
        Self::Resettle {
            name: name.to_owned(),
            value: value.map(str::to_owned),
            recorded: recorded.map(str::to_owned),
            filed: filed.map(str::to_owned),
        }
    }

    /// Hold what the secret `name` held `earlier` again, where what is `kept` is still what
    /// the change left.
    fn rehold(name: &str, [earlier, kept, filed]: [Option<&str>; 3]) -> Self {
        Self::Rehold {
            name: name.to_owned(),
            earlier: earlier.map(str::to_owned),
            kept: kept.map(str::to_owned),
            filed: filed.map(str::to_owned),
        }
    }

    /// Give `grant` to `plugin` again where `give`, and end it otherwise.
    fn regrant(plugin: &str, grant: &crate::plugin::Grant, give: bool) -> Self {
        Self::Regrant {
            plugin: plugin.to_owned(),
            grant: grant.clone(),
            give,
        }
    }
}

impl Change {
    /// Whether it wrote nothing a reversal puts back: a preset handed to the quality sync
    /// with no diff, which wrote nothing to the curator and stays the operator's choice, and
    /// the record of files deleted, which nothing brings back.
    #[must_use]
    pub const fn wrote_nothing(&self) -> bool {
        matches!(
            self.kind,
            Kind::QualitySynced {
                unread: Some(_),
                ..
            } | Kind::Deleted { .. }
        )
    }

    /// The action that reverses this change.
    #[must_use]
    pub fn undo(&self) -> Undo {
        Undo {
            target: self.target.clone(),
            action: self.reversal(),
        }
    }

    /// What reversing this change does.
    fn reversal(&self) -> Action {
        match &self.kind {
            Kind::Created { resource, id } => Action::remove(resource, id),
            Kind::Set {
                key,
                previous,
                current,
            } => Action::restore(key, previous.as_deref(), current),
            Kind::Made { path } => Action::Delete { path: path.clone() },
            Kind::Region {
                path,
                key,
                owner,
                written,
            } => Action::withdraw(path, key, owner, *written),
            Kind::Rewritten {
                path,
                previous,
                written,
            } => Action::rewind(path, previous, *written),
            Kind::Seeded {
                path,
                plugin,
                secret,
                written,
            } => Action::reseed(path, plugin, secret, *written),
            Kind::Copied { volume, to } => Action::keep_copy(volume, to),
            Kind::Renamed { from, to } => Action::rename_back(from, to),
            Kind::Moved { from, to } => Action::move_back(from, to),
            Kind::Pinned {
                previous, current, ..
            } => Action::repin(previous, current),
            Kind::Configured {
                resource,
                id,
                field,
                previous,
                ..
            } => Action::reconfigure(resource, id, field, previous.as_deref()),
            Kind::KeyMinted { name, .. } | Kind::KeyCollected { name, .. } => {
                Action::Revoke { name: name.clone() }
            }
            Kind::KeyRevoked { name, .. } => Action::Reinstate { name: name.clone() },
            Kind::DeviceKeyRegistered { name, .. } => Action::RevokeDevice { name: name.clone() },
            Kind::DeviceKeyRevoked { name } => Action::ReinstateDevice { name: name.clone() },
            Kind::PushEndpointRegistered { name } | Kind::PushEndpointRemoved { name } => {
                Action::PushEndpoint { name: name.clone() }
            }
            Kind::DeviceApproved { member } => Action::let_in(member),
            Kind::DeviceKeyMetadataImported { serial } => Action::KeepMetadata { serial: *serial },
            Kind::Setting {
                name,
                previous,
                current,
                filed,
                ..
            } => Action::resettle(name, [previous, current, filed].map(Option::as_deref)),
            Kind::Secret {
                name,
                previous,
                current,
                filed,
                ..
            } => Action::rehold(name, [previous, current, filed].map(Option::as_deref)),
            Kind::Filtered {
                id,
                previous,
                current,
                ..
            } => Action::refilter(id, previous.as_deref(), current.as_deref()),
            Kind::Granted {
                plugin,
                grant,
                given,
            } => Action::regrant(plugin, grant, !given),
            Kind::Overlaid { path, .. } => Action::Leave { path: path.clone() },
            Kind::Ran { service, running } => Action::run(service, !running),
            Kind::Restarted { service } => Action::run(service, true),
            Kind::RoutedOut { service, .. } => Action::unrouted(service),
            Kind::Certified { service, .. } => Action::unreplaced(service),
            Kind::Repinned { .. } => Action::Unrepinned,
            Kind::MovedInPlace { service, .. } => Action::unmoved(service),
            Kind::QualitySynced { curator, .. } => Action::unsynced(curator),
            Kind::Unqueued {
                kind,
                title,
                release,
            } => Action::regrab(*kind, title, release),
            Kind::Asked {
                unit,
                reference,
                kept,
                whole,
            } => Action::unask(*unit, reference, kept, *whole),
            Kind::Deleted { files } => Action::undeleted(files),
            Kind::Cleaned { path, .. } => Action::LeaveCleaned { path: path.clone() },
        }
    }
}
