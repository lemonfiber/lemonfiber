use lemonfiber_core::app::plugins;
use lemonfiber_core::app::{Allowance, Command, Filling, Linking, QualityAction, Setting, Waiting};
use lemonfiber_core::audio::Format;
use lemonfiber_core::quality::Preset;

use super::{
    Destination, Hostable, Keeping, Queueing, Wanted, bundling, configuration, credentials,
    hosting, household, invitation, letting, quality, queue, reissued, restarting, sharing, traced,
};
use super::{alerts, diagnosing, moving, narrowed, walked};
use crate::exit::USAGE;
use lemonfiber::cli::{
    AlertCommand, Asked, Authoring, ConfigAction, HostingCommand, HouseholdCommand, Kept,
    QualityCommand, QueueCommand, RawAllowance, RawBandwidth, RawCredentials, RawUnrated, Taken,
    UpdateCommand,
};
use lemonfiber_core::alert::Appetite;
use lemonfiber_core::app::Asking;
use lemonfiber_core::app::{AlertAction, BandwidthAsked};
use lemonfiber_core::app::{Answer, Arranged, Chosen, Decision};
use lemonfiber_core::asking::Policy;
use lemonfiber_core::bundle::Filenames;
use lemonfiber_core::doctor::Narrowing;
use lemonfiber_core::ports::service::{Quota, Unrated};

mod choices;
mod household;
mod machine;

/// The three key commands reach the core as the operator at this terminal asks them.
#[test]
fn the_push_endpoint_commands_reach_the_core_as_the_operator_asks_them() {
    use lemonfiber::cli::{PushEndpointCommand, RawPushEndpoint};
    use lemonfiber_core::push::run::Asked;
    assert_eq!(
        super::pushing(RawPushEndpoint {
            action: PushEndpointCommand::List,
        }),
        Command::PushEndpoints(Asked::List { owner: None })
    );
    assert_eq!(
        super::pushing(RawPushEndpoint {
            action: PushEndpointCommand::Remove {
                name: "pixel".to_owned(),
            },
        }),
        Command::PushEndpoints(Asked::Remove {
            name: "pixel".to_owned(),
            owner: None,
        })
    );
}

#[test]
fn the_key_commands_reach_the_core_as_the_operator_asks_them() {
    use lemonfiber::cli::{KeyCommand, RawKey};
    use lemonfiber_core::keys::Minter;
    use lemonfiber_core::keys::run::Asked as Keyed;
    let minted = super::keyed(RawKey {
        action: KeyCommand::Mint {
            name: "ha".to_owned(),
            scope: "act".to_owned(),
            purpose: "home-assistant".to_owned(),
            claim: true,
        },
    });
    assert_eq!(
        minted,
        Command::Keys(Keyed::Mint {
            name: "ha".to_owned(),
            scope: "act".to_owned(),
            purpose: "home-assistant".to_owned(),
            by: Minter::Operator,
            claim: true,
            proving: None,
        })
    );
    assert_eq!(
        super::keyed(RawKey {
            action: KeyCommand::List,
        }),
        Command::Keys(Keyed::List {
            by: Minter::Operator
        })
    );
    assert_eq!(
        super::keyed(RawKey {
            action: KeyCommand::Revoke {
                name: "ha".to_owned(),
            },
        }),
        Command::Keys(Keyed::Revoke {
            name: "ha".to_owned(),
            by: Minter::Operator,
        })
    );
}

/// Pairing and the certificate reach the core as asked.
#[test]
fn pairing_and_the_certificate_reach_the_core_as_asked() {
    use lemonfiber::cli::{CompanionCommand, RawCompanion};
    use lemonfiber_core::companion::Asked as Paired;
    assert_eq!(
        super::paired(&RawCompanion {
            action: CompanionCommand::Pair,
        }),
        Command::Companion(Paired::Pair)
    );
    assert_eq!(
        super::paired(&RawCompanion {
            action: CompanionCommand::Certificate {
                offer: Some("00000000".to_owned()),
            },
        }),
        Command::Companion(Paired::Certificate {
            agreement: Some("00000000".to_owned()),
            from: None,
        })
    );
}

#[test]
fn metadata_reaches_the_core_as_its_file_holds_it_and_an_unreadable_file_is_refused() {
    use lemonfiber::cli::{DeviceKeyCommand, RawDeviceKey};
    use lemonfiber_core::device_keys::run::Asked as Devices;
    let scratch = lemonfiber_fixtures::scratch::Scratch::new("translate-metadata");
    let file = scratch.join("blob.jwt");
    let _ = std::fs::write(&file, "header.payload.signature");
    let asked = |file| RawDeviceKey {
        action: DeviceKeyCommand::Metadata { file },
    };
    assert_eq!(
        super::device_keyed(&asked(file)),
        Ok(Command::DeviceKeys(Devices::Import {
            metadata: "header.payload.signature".to_owned(),
            password: false,
            from: None,
        }))
    );
    assert_eq!(
        super::device_keyed(&asked(scratch.join("absent.jwt"))),
        Err(crate::exit::USAGE)
    );
}
