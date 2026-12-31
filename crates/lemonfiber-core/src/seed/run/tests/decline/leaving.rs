//! The media server a household moved away from holds no key of the decline service's any more.

use super::*;
use crate::app::keys_handed::{on_record, Handed, KeysHanded};
use crate::config::paths::KEYS_HANDED;
use crate::ports::service::Astray;
use crate::seed::Wiring;
use crate::test_support::{first_party, CONTRACTED_PORT, MEDIA_ADAPTER};
use lemonfiber_sidecar::TokenHash;

/// The loopback port the adapter of the media server the household moved to is published on.
const ELSEWHERE: u16 = 9090;

/// The keys `http` was asked to revoke.
pub(super) fn revoked_on(http: &Fake) -> Vec<String> {
    http.requests()
        .into_iter()
        .filter(|asked| asked.url.ends_with(media::serve("revoke")))
        .filter_map(|asked| serde_json::from_str::<serde_json::Value>(asked.body.as_deref()?).ok())
        .filter_map(|asked| asked.get("key")?.as_str().map(str::to_owned))
        .collect()
}

/// The server the household left, as its adapter answers.
struct Before<'b> {
    /// Whether lemonfiber can administer it.
    reached: bool,
    /// What it files under the service's name, each time it is asked; nothing where it does not
    /// say.
    filed: &'b [&'b [&'b str]],
    /// What it answers a revocation with.
    revoking: Answer,
    /// What it answers when asked what else it holds under that name.
    astray: Answer,
    /// Whether the key was on record as handed out there.
    recorded: bool,
    /// Whether its plugin was taken out of the stack since.
    removed: bool,
}

impl Before<'_> {
    /// One that files the key `before`, which is on record, and gives it up.
    fn giving_up() -> Self {
        Self {
            reached: true,
            filed: &[&["before"], &[]],
            revoking: media::taken(),
            astray: media::answered::<Vec<Astray>>(&Vec::new()),
            recorded: true,
            removed: false,
        }
    }
}

/// What a seed came to in a household that moved to another plugin's media server, which files
/// the service's own key.
struct Moved {
    /// What it says, the server it acts on now first.
    said: Vec<Wiring>,
    /// The keys it revoked.
    revoked: Vec<String>,
    /// The names of the servers a key is on record at afterwards.
    on_record: Vec<String>,
}

/// The seed of a household that moved away from `before`.
async fn moved_away(name: &str, before: Before<'_>) -> Moved {
    let left = |operation| media::MOVED.at("media.serve", 1, operation);
    let here = |operation| {
        let served = crate::test_support::adapted::Adapted {
            port: ELSEWHERE,
            ..media::MOVED
        };
        served.at("media.serve", 1, operation)
    };
    let filed = if before.filed.is_empty() {
        vec![media::refusing()]
    } else {
        before.filed.iter().map(media::answered).collect()
    };
    let http = Fake::by_path_in_turn(vec![
        (left("filed_as"), filed),
        (left("revoke"), vec![before.revoking]),
        (left("astray"), vec![before.astray]),
        (here("filed_as"), vec![media::answered(&["kept"])]),
    ]);
    let (mut ctx, at, _) = decline_ctx(name, before.reached, Some("kept"), http.clone());
    ctx.seams.engine = Arc::new(
        Reporting::holding(&[MEDIA_ADAPTER], Lifecycle::Running, Health::Healthy)
            .forwarding(&[(MEDIA_ADAPTER, "127.0.0.1", ELSEWHERE, CONTRACTED_PORT)])
            .over(Arc::clone(&ctx.seams.engine)),
    );
    ctx.seams.confined = crate::test_support::adapted::holding_keys(
        Arc::clone(&ctx.seams.confined),
        &[MEDIA_ADAPTER],
    );
    let installed: Vec<_> = media::moved()
        .into_iter()
        .filter(|_| !before.removed)
        .chain(REQUESTS.installed())
        .chain([
            crate::test_support::a_contracted_media_server(None),
            a_contracted_decline(),
        ])
        .collect();
    let trusted: Vec<_> = DECLINE_TRUSTED
        .into_iter()
        .chain(first_party("contracted"))
        .collect();
    let fillers = crate::test_support::stack_fillers_choosing(
        stack(true),
        &installed,
        (Some(&at), &super::super::beside_the_bundle(&trusted)),
        &crate::wiring::Chosen::read(Some(&format!("identity.source={MEDIA_ADAPTER}"))),
    );
    if before.recorded {
        let handed = Handed {
            server: media::PLUGIN.to_owned(),
            name: "Jellyfin".to_owned(),
            hash: TokenHash::of("before").as_str().to_owned(),
            at: crate::instant::Instant::EPOCH,
        };
        let held = KeysHanded { keys: vec![handed] };
        crate::app::record::keep_beside(&ctx, KEYS_HANDED, &held);
    }

    let said = super::super::super::decline::seed_decline_key(&ctx, &stack(true), &fillers).await;

    Moved {
        said,
        revoked: revoked_on(&http),
        on_record: on_record(&ctx)
            .unwrap_or_default()
            .into_iter()
            .map(|one| one.name)
            .collect(),
    }
}

/// Whether `moved` left a key at Jellyfin that is said under that server's own name, for a
/// reason holding `why`, with how it is taken out there by hand.
fn says_what_was_left(moved: &Moved, why: &str) -> bool {
    let [now, left] = moved.said.as_slice() else {
        return false;
    };
    let words = format!("{left:?}");
    now.state == State::AlreadyWired
        && left.connection == "The decline service's own Jellyfin key"
        && matches!(&left.state, State::Failed { detail } if detail.contains(why))
        && words.contains("remove the key called lemonfiber-decline")
        && moved.on_record.contains(&"Jellyfin".to_owned())
}

/// Its key is taken off the server the household left, which is read back, and the one the
/// service holds stays and is on record where it is now.
#[tokio::test]
async fn the_key_is_taken_off_the_server_the_household_left() {
    let moved = moved_away("decline-left", Before::giving_up()).await;

    let states: Vec<_> = moved.said.iter().map(|one| one.state.clone()).collect();
    assert_eq!(states, [State::AlreadyWired]);
    assert_eq!(moved.revoked, ["before"]);
    assert_eq!(moved.on_record.len(), 1);
    assert!(!moved.on_record.contains(&"Jellyfin".to_owned()));
}

/// A server that does not give the key up, in whichever way, is said by its own name, and the
/// key stays on record.
#[tokio::test]
async fn a_key_left_behind_is_said_under_the_server_it_is_at() {
    let astray = Astray {
        id: "7".to_owned(),
        name: APP.to_owned(),
        removed_in: "its keys".to_owned(),
    };
    for (case, before, why) in [
        (
            "refuses",
            Before {
                filed: &[&["before"]],
                revoking: media::refusing(),
                ..Before::giving_up()
            },
            "",
        ),
        (
            "keeps",
            Before {
                filed: &[&["before"]],
                ..Before::giving_up()
            },
            "Jellyfin still holds it",
        ),
        (
            "unknown",
            Before {
                filed: &[&[]],
                astray: media::answered(&vec![astray]),
                ..Before::giving_up()
            },
            "does not know any more",
        ),
        (
            "another",
            Before {
                filed: &[&["other"]],
                revoking: media::refusing(),
                ..Before::giving_up()
            },
            "",
        ),
        (
            "untold",
            Before {
                astray: media::refusing(),
                ..Before::giving_up()
            },
            "does not say whether it holds a key",
        ),
        (
            "unreached",
            Before {
                reached: false,
                ..Before::giving_up()
            },
            "cannot read the keys of Jellyfin",
        ),
        (
            "removed",
            Before {
                removed: true,
                ..Before::giving_up()
            },
            "not part of the stack any more",
        ),
    ] {
        let moved = moved_away(&format!("decline-left-{case}"), before).await;

        assert!(says_what_was_left(&moved, why), "{case}: {:?}", moved.said);
    }
}

/// A server that was never handed a key has nothing to give up, whether or not it is reached.
#[tokio::test]
async fn a_server_that_was_never_handed_a_key_is_not_named() {
    for (name, reached, filed) in [
        ("decline-left-none", true, &[&[][..]][..]),
        ("decline-left-unread", false, &[&["before"][..]][..]),
    ] {
        let before = Before {
            reached,
            filed,
            recorded: false,
            ..Before::giving_up()
        };

        let moved = moved_away(name, before).await;

        assert_eq!(moved.said.len(), 1, "{name}: {:?}", moved.said);
        assert!(moved.revoked.is_empty(), "{name}");
    }
}

/// Where the key is held cannot be written down, so a later move could forget it: that is said.
#[tokio::test]
async fn a_key_whose_place_cannot_be_written_down_is_said() {
    let http = serving(&["kept"], "fresh", true);
    let (ctx, at, _) = decline_ctx("decline-unrecorded", true, Some("kept"), http.clone());
    let _ = std::fs::write(at.join(KEYS_HANDED), "not a record");

    let said = super::super::super::decline::seed_decline_key(
        &ctx,
        &stack(true),
        &guarded(stack(true), &at),
    )
    .await;

    let words = format!("{said:?}");
    assert!(words.contains("could not be written down"), "{words}");
}

/// A server from before that does not say what it holds is named, whether or not a key is on
/// record there: silence would read as there being none.
#[tokio::test]
async fn a_server_that_does_not_say_what_it_holds_is_named() {
    for (name, recorded) in [
        ("decline-left-mute", true),
        ("decline-left-mute-new", false),
    ] {
        let before = Before {
            filed: &[],
            recorded,
            ..Before::giving_up()
        };

        let moved = moved_away(name, before).await;

        let connections: Vec<_> = moved.said.iter().map(|one| &one.connection).collect();
        assert_eq!(connections.len(), 2, "{name}: {connections:?}");
        assert!(
            matches!(
                moved.said.last().map(|one| &one.state),
                Some(State::Failed { .. })
            ),
            "{name}: {:?}",
            moved.said
        );
    }
}

/// A key is on record before it is handed over, so a run cut off right after leaves none that
/// nobody knows of. One the service did not take stays on record until it is seen to be gone.
#[tokio::test]
async fn a_key_is_on_record_before_it_is_handed_over() {
    let http = Fake::by_path(vec![
        (media::serve("filed_as"), media::answered(&["other"])),
        (media::serve("mint"), media::answered(&"fresh")),
        (media::serve("revoke"), media::refusing()),
    ]);
    let refusing = Decline::holding("lost", &[]).refusing(&["hold"]);
    let (ctx, at, _) = decline_ctx_beside("decline-cut-off", true, refusing, http);

    let said = super::super::super::decline::seed_decline_key(
        &ctx,
        &stack(true),
        &guarded(stack(true), &at),
    )
    .await;

    let held = on_record(&ctx).unwrap_or_default();
    let fresh = TokenHash::of("fresh");
    assert!(
        held.iter().any(|one| one.hash == fresh.as_str()),
        "{held:?} {said:?}"
    );
}
