use lemonfiber_core::app::Command;

use super::super::{callable_by_a_key, may, Door, Permitted};
use super::{key, member, ASKING, SOMEBODY_ELSE};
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

/// A member's flag of a subtitle is made as that member whoever it names, from their own
/// session and from a key scoped to them, and is no key's to make otherwise.
#[test]
fn a_subtitle_flag_is_the_asking_members_own() {
    use lemonfiber_core::app::Viewing;
    use lemonfiber_core::keys::Scope;
    let flag = |member: &str| {
        Command::Viewing(Viewing::FlagSubtitle {
            member: member.to_owned(),
            id: "f1".to_owned(),
            language: "nl".to_owned(),
        })
    };
    let theirs = key(Scope::Member {
        id: ASKING.to_owned(),
        name: "ana".to_owned(),
    });
    for caller in [member(), theirs] {
        assert_eq!(
            may(&caller, Door::Acting, flag(SOMEBODY_ELSE)),
            Permitted::This(flag(ASKING))
        );
    }
    assert!(!callable_by_a_key(&flag(ASKING)));
}

/// The household's subtitle languages are read alike by the operator, a member, a key
/// scoped to a member and a key whose scope reaches reads, and taken from no caller.
#[test]
fn the_household_subtitle_languages_are_read_by_everyone_in_it() {
    use lemonfiber_core::keys::Scope;
    let read = Command::Subtitles(lemonfiber_core::app::SubtitlesAction::Languages);
    let theirs = key(Scope::Member {
        id: ASKING.to_owned(),
        name: "ana".to_owned(),
    });
    for caller in [
        Caller::Operator,
        member(),
        theirs,
        key(Scope::Read),
        key(Scope::Act),
    ] {
        assert_eq!(
            may(&caller, Door::Reading, read.clone()),
            Permitted::This(read.clone())
        );
    }
    assert!(!callable_by_a_key(&read));
}

/// The code another device shows is approved from a member's own session alone, for that
/// member whoever it names, and refused to the operator and to every key.
#[test]
fn a_device_is_let_in_from_the_members_own_session_alone() {
    use lemonfiber_core::app::{Shown, Viewing};
    use lemonfiber_core::keys::Scope;
    let approve = |member: &str| {
        Command::Viewing(Viewing::ApproveDevice {
            member: member.to_owned(),
            code: Shown("482913".to_owned()),
        })
    };
    assert_eq!(
        may(&member(), Door::Acting, approve(SOMEBODY_ELSE)),
        Permitted::This(approve(ASKING))
    );
    let theirs = key(Scope::Member {
        id: ASKING.to_owned(),
        name: "ana".to_owned(),
    });
    for caller in [
        Caller::Machine,
        Caller::Operator,
        theirs,
        key(Scope::Read),
        key(Scope::Act),
    ] {
        assert_eq!(
            may(&caller, Door::Acting, approve(ASKING)),
            Permitted::Nothing
        );
    }
    assert!(!callable_by_a_key(&approve(ASKING)));
}
