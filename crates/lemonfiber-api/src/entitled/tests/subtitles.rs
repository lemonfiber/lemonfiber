use lemonfiber_core::app::Command;

use super::super::{callable_by_a_key, may, Door, Permitted};
use super::{key, member, ASKING};
use crate::admission::Caller;

/// The subtitle finder is the operator's: its read is answered to them and to a key whose
/// scope reaches reads, a fetch and a proof to them alone, and all three are refused to a
/// member and to a key scoped to a member.
#[test]
fn the_subtitle_finder_is_the_operators_alone() {
    use lemonfiber_core::app::SubtitlesAction;
    use lemonfiber_core::keys::Scope;
    let show = Command::Subtitles(SubtitlesAction::Show);
    let acts = [
        Command::Subtitles(SubtitlesAction::Fetch { item: None }),
        Command::Subtitles(SubtitlesAction::Prove),
    ];
    for caller in [Caller::Operator, key(Scope::Read), key(Scope::Act)] {
        assert_eq!(
            may(&caller, Door::Reading, show.clone()),
            Permitted::This(show.clone())
        );
    }
    for act in &acts {
        assert_eq!(
            may(&Caller::Operator, Door::Acting, act.clone()),
            Permitted::This(act.clone())
        );
        assert!(!callable_by_a_key(act));
        for scope in [Scope::Read, Scope::Act] {
            assert!(matches!(
                may(&key(scope), Door::Acting, act.clone()),
                Permitted::NotForAKey(_)
            ));
        }
    }
    let theirs = || {
        key(Scope::Member {
            id: ASKING.to_owned(),
            name: "ana".to_owned(),
        })
    };
    for command in std::iter::once(show).chain(acts) {
        for door in [Door::Reading, Door::Acting] {
            for caller in [member(), theirs()] {
                assert_eq!(may(&caller, door, command.clone()), Permitted::Nothing);
            }
        }
    }
}
