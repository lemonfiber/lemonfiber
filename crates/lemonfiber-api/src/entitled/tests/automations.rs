use lemonfiber_core::app::{AnnounceAction, Automating, Command, CrossSeedAction};
use lemonfiber_core::keys::Scope;

use super::super::{callable_by_a_key, may, Door, Permitted};
use super::{key, member, ASKING};
use crate::admission::Caller;

/// Cross-seeding and announce-driven grabbing are the operator's: each read is answered to
/// them and to a key whose scope reaches reads, each act to them alone, and every read and
/// act is refused to a member and to a key scoped to a member.
#[test]
fn the_automations_beside_the_stack_are_the_operators_alone() {
    let reads = [
        Command::Automations(Automating::CrossSeed(CrossSeedAction::Show)),
        Command::Automations(Automating::Announce(AnnounceAction::Show)),
    ];
    let acts = [
        Command::Automations(Automating::CrossSeed(CrossSeedAction::Search)),
        Command::Automations(Automating::CrossSeed(CrossSeedAction::Prove)),
        Command::Automations(Automating::Announce(AnnounceAction::Reload)),
        Command::Automations(Automating::Announce(AnnounceAction::Replay {
            line: "New Torrent: Sintel".to_owned(),
            tracker: "tracker".to_owned(),
            filter: None,
        })),
        Command::Automations(Automating::Announce(AnnounceAction::Prove)),
    ];
    for read in &reads {
        for caller in [Caller::Operator, key(Scope::Read), key(Scope::Act)] {
            assert_eq!(
                may(&caller, Door::Reading, read.clone()),
                Permitted::This(read.clone())
            );
        }
    }
    for act in &acts {
        assert_eq!(
            may(&Caller::Operator, Door::Acting, act.clone()),
            Permitted::This(act.clone())
        );
        assert!(!callable_by_a_key(act));
    }
    let theirs = || {
        key(Scope::Member {
            id: ASKING.to_owned(),
            name: "ana".to_owned(),
        })
    };
    for command in reads.into_iter().chain(acts) {
        for door in [Door::Reading, Door::Acting] {
            for caller in [member(), theirs()] {
                assert_eq!(may(&caller, door, command.clone()), Permitted::Nothing);
            }
        }
    }
}
