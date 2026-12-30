use lemonfiber_core::app::{
    AnnounceAction, Automating, CleanupAction, Command, CrossSeedAction, DraftedFilter,
    FilterAction, MetricsAction, PlaybackStatsAction, WatchedAction, Which,
};
use lemonfiber_core::keys::Scope;

use super::super::{callable_by_a_key, may, Door, Permitted};
use super::{key, member, ASKING};
use crate::admission::Caller;

/// Cross-seeding, announce-driven grabbing, the record of viewing and library cleanup are the
/// operator's: each read is answered to them and to a key whose scope reaches reads, each act
/// to them alone, and every read and act is refused to a member and to a key scoped to a
/// member.
#[test]
fn the_automations_beside_the_stack_are_the_operators_alone() {
    let reads = [
        Command::Automations(Automating::CrossSeed(CrossSeedAction::Show)),
        Command::Automations(Automating::Announce(AnnounceAction::Show)),
        Command::Automations(Automating::PlaybackStats(PlaybackStatsAction::Show)),
        Command::Automations(Automating::Cleanup(CleanupAction::Show)),
        Command::Automations(Automating::Metrics(MetricsAction::Show)),
        Command::Automations(Automating::Metrics(MetricsAction::Dashboard {
            name: "stack".to_owned(),
            range: None,
        })),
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
        Command::Automations(Automating::Announce(AnnounceAction::Filter(
            FilterAction::Save {
                drafted: Box::new(DraftedFilter {
                    name: "films".to_owned(),
                    enabled: true,
                    trackers: vec!["tracker".to_owned()],
                    destination: "Films".to_owned(),
                    limit: None,
                    wants: lemonfiber_core::ports::service::AnnounceWants::default(),
                    priority: 0,
                }),
                replaces: None,
                confirm: false,
            },
        ))),
        Command::Automations(Automating::Announce(AnnounceAction::Filter(
            FilterAction::Switch {
                which: Which::Id("a".to_owned()),
                revision: Some("1".to_owned()),
                enabled: true,
            },
        ))),
        Command::Automations(Automating::Announce(AnnounceAction::Filter(
            FilterAction::Remove {
                which: Which::Id("a".to_owned()),
                revision: Some("1".to_owned()),
                confirm: true,
            },
        ))),
        Command::Automations(Automating::PlaybackStats(PlaybackStatsAction::Backfill)),
        Command::Automations(Automating::PlaybackStats(PlaybackStatsAction::Prove)),
        Command::Automations(Automating::PlaybackStats(PlaybackStatsAction::Record)),
        Command::Automations(Automating::PlaybackStats(PlaybackStatsAction::Forget {
            confirm: true,
        })),
        Command::Automations(Automating::Cleanup(CleanupAction::Plan)),
        Command::Automations(Automating::Cleanup(CleanupAction::Apply {
            id: "a".repeat(64),
        })),
        Command::Automations(Automating::Cleanup(CleanupAction::Prove)),
        Command::Automations(Automating::Metrics(MetricsAction::Scrape)),
        Command::Automations(Automating::Metrics(MetricsAction::Regenerate)),
        Command::Automations(Automating::Metrics(MetricsAction::Prove)),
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

/// Whatever member a viewing-history command named.
fn named(member: &str) -> [Command; 2] {
    [
        Command::Automations(Automating::Watched(WatchedAction::Show {
            member: member.to_owned(),
        })),
        Command::Automations(Automating::Watched(WatchedAction::Hide {
            member: member.to_owned(),
            hidden: true,
        })),
    ]
}

/// A member's viewing history is answered to them alone, as theirs whoever the request
/// named, at a session of their own or a key scoped to them; hiding it is their session's
/// alone; and the operator and a key reaching reads or acts are refused both.
#[test]
fn a_viewing_history_is_its_members_alone() {
    let [show, hide] = named("someone-else");
    let [their_show, their_hide] = named(ASKING);
    assert_eq!(
        may(&member(), Door::Reading, show.clone()),
        Permitted::This(their_show.clone())
    );
    assert_eq!(
        may(&member(), Door::Acting, hide.clone()),
        Permitted::This(their_hide)
    );
    let theirs = key(Scope::Member {
        id: ASKING.to_owned(),
        name: "ana".to_owned(),
    });
    assert_eq!(
        may(&theirs, Door::Reading, show.clone()),
        Permitted::This(their_show)
    );
    assert_eq!(may(&theirs, Door::Acting, hide.clone()), Permitted::Nothing);
    for caller in [Caller::Machine, Caller::Operator] {
        for (door, command) in [(Door::Reading, &show), (Door::Acting, &hide)] {
            assert_eq!(may(&caller, door, command.clone()), Permitted::Nothing);
        }
    }
    for scope in [Scope::Read, Scope::Act] {
        assert_eq!(
            may(&key(scope.clone()), Door::Reading, show.clone()),
            Permitted::Nothing
        );
        assert!(!matches!(
            may(&key(scope), Door::Acting, hide.clone()),
            Permitted::This(_)
        ));
    }
}
