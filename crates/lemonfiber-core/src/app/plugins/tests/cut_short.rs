//! An install of a part this build carries, whose id the stack has a service of its own of, cut
//! off before it was done: what it left is stopped, and nothing runs the stack's own in its place
//! until the part is installed.

use super::embedding::unmoved;
use super::fetching::Serving;
use super::offline::{refusing, up, watching, yes};
use super::*;
use crate::app::plugins::cut_off::unfinished;
use crate::app::plugins::moving_in::Ran;
use crate::app::{Command, Outcome};
use crate::error::codes::life::{OFFLINE_INSTALL_UNANSWERED, OFFLINE_INSTALL_UNHELD};
use crate::plugin::Installed;
use crate::ports::docker::{Health, Lifecycle};
use crate::ports::machine::{Power, Started, Supply};
use crate::settings::before::Begun;
use crate::stack::compose::Action;
use crate::test_support::Reporting;

/// Two parts this build carries that belong to whoever comes to them first: one claimed over
/// `owner.claim`, and a request service.
const PARTS: [&str; 2] = ["audiobookshelf", "seerr"];

/// When the install that was cut off began.
pub(super) const AT: crate::instant::Instant = crate::instant::Instant::from_seconds(100);

/// What installing `part` from this build records.
pub(super) fn carried(part: &str) -> Installed {
    crate::test_support::adapted::installed_parts()
        .into_iter()
        .find(|one| one.plugin == part)
        .unwrap_or_else(|| unreachable!("this build carries {part}"))
}

/// A machine that has run every part this build carries, where an install of `part` was cut off
/// once its containers ran and before the register held it.
fn cut_short(name: &str, part: &str, serving: &Arc<Serving>) -> Ctx {
    let mut ctx = unmoved(name, serving);
    let would = carried(part);
    let services: Vec<&str> = would
        .services
        .iter()
        .map(|placed| placed.service.as_str())
        .collect();
    ctx.seams.runner = serving.clone();
    ctx.seams.engine = Arc::new(Reporting::holding(
        &services,
        Lifecycle::Running,
        Health::Healthy,
    ));
    let at = crate::settings::before::record_of(&ctx, part).unwrap_or_default();
    assert!(std::fs::create_dir_all(at.parent().unwrap_or(&at)).is_ok());
    let begun = Begun {
        installed: would,
        stood: None,
    };
    let record = serde_json::to_vec(&begun).unwrap_or_default();
    assert!(std::fs::write(&at, record).is_ok());
    made(&ctx, part, &at);
    ctx
}

/// The file at `at` put on the record as one an install of `part` made.
pub(super) fn made(ctx: &Ctx, part: &str, at: &Path) {
    let path = at.display().to_string();
    let change = Change {
        at: AT,
        operation: crate::plugin::owner(part),
        target: path.clone(),
        kind: crate::journal::Kind::Made { path },
    };
    journal(ctx, change);
}

/// The entry of `part` in the project written as `text`: the profiles it is written under, and
/// each port it publishes.
pub(super) fn written(text: &str, part: &str) -> (Vec<String>, Vec<String>) {
    let project: serde_norway::Value = serde_norway::from_str(text).unwrap_or_default();
    let entry = project
        .get("services")
        .and_then(|services| services.get(part))
        .cloned()
        .unwrap_or_default();
    let listed = |key: &str| -> Vec<String> {
        entry
            .get(key)
            .and_then(serde_norway::Value::as_sequence)
            .into_iter()
            .flatten()
            .filter_map(serde_norway::Value::as_str)
            .map(str::to_owned)
            .collect()
    };
    (listed("profiles"), listed("ports"))
}

/// Whether the entry of `part` in the project written as `text` starts with nothing and is
/// published on this machine alone, if at all.
fn held_back(text: &str, part: &str) -> bool {
    let (profiles, ports) = written(text, part);
    let held = [crate::project::WAITING, crate::project::UNEGRESSED];
    profiles
        .first()
        .is_some_and(|one| held.contains(&one.as_str()))
        && ports.iter().all(|port| port.starts_with("127.0.0.1:"))
}

/// Whether anything that ran on `serving` would start `part`.
pub(super) fn started(serving: &Serving, part: &str) -> bool {
    serving.ran().iter().any(|argv| {
        argv.iter().any(|word| word == "up" || word == "start")
            && argv.iter().any(|word| word == part)
    })
}

/// Whether the container of `part` was stopped on `serving`.
pub(super) fn stopped(serving: &Serving, part: &str) -> bool {
    let id = format!("id-{part}");
    serving
        .ran()
        .iter()
        .any(|argv| argv.iter().any(|word| word == "stop") && argv.contains(&id))
}

/// The machine of `ctx` coming back from a restart with nobody there.
pub(super) async fn returned(ctx: &Ctx) {
    let machine = Arc::new(lemonfiber_fixtures::machine::Booted {
        at: Some(1_000),
        power: Some(Power::Mains),
    });
    let mut returning = crate::autostart::Returning::default().answering(true);
    returning.started(&[]);
    crate::autostart::run::save(ctx, &returning);
    let ctx = ctx
        .clone()
        .with_started(Arc::clone(&machine) as Arc<dyn Started>)
        .with_power(machine as Arc<dyn Supply>);
    let _ = crate::app::dispatch(Command::AtBoot, &ctx).await;
}

/// `part` cut off at `ctx`, whose machine comes back from a restart with nobody there.
async fn at_login(ctx: &Ctx, part: &str) {
    returned(ctx).await;
    let project = stack_of(ctx).join(crate::project::FILE);
    let text = std::fs::read_to_string(project).unwrap_or_default();
    assert!(held_back(&text, part), "{part}: {:?}", written(&text, part));
}

/// **What an install that was cut off left never comes back as the stack's own service**: an up, a
/// seed and the start at login each stop its containers, the part and the service in front of it
/// alike, the up offers its install again, and the project as any start writes it holds the
/// stack's own of that id back, on no port of the network.
#[tokio::test(start_paused = true)]
async fn an_install_cut_off_never_comes_back_as_the_stacks_own_service() {
    for part in PARTS {
        for way in ["up", "seed", "login"] {
            let serving = watching();
            let ctx = cut_short(&format!("cut-short-{part}-{way}"), part, &serving);

            match way {
                "up" => {
                    let every = Command::Up {
                        forms: Vec::new(),
                        offer: None,
                    };
                    let report = crate::app::dispatch(every, &ctx).await;
                    let offers = matches!(&report, Ok(Outcome::Lifecycle(one))
                        if one.installing.iter().any(|install| install.plugin == part)
                            && !one.moves.iter().any(|offered| offered.plugin == part));
                    assert!(offers, "{part}: {report:?}");
                }
                "seed" => {
                    let seeded = crate::seed::run::seed(&ctx, false).await;
                    assert!(seeded.is_ok(), "{part}: {seeded:?}");
                }
                _ => at_login(&ctx, part).await,
            }

            let ran = serving.ran();
            assert!(stopped(&serving, part), "{part} {way}: {ran:?}");
            assert!(!started(&serving, part), "{part} {way}: {ran:?}");
            let Ok(manifest) = ctx.stack.manifest() else {
                unreachable!("the shipped stack is read");
            };
            let text = crate::app::project::current(&ctx, &manifest, &[]).text;
            let entry = written(&text, part);
            assert!(held_back(&text, part), "{part} {way}: {entry:?}");
        }
    }
}

/// A start naming the stack's own service of that id is refused, with what offers its install.
#[tokio::test]
async fn a_start_naming_the_stacks_own_service_is_refused_while_its_install_is_cut_off() {
    let serving = watching();
    let ctx = cut_short("cut-short-named", "audiobookshelf", &serving);

    let action = Action::Start(vec!["audiobookshelf".to_owned()]);
    let refused = crate::app::engine::lifecycle(&ctx, &[], &action)
        .await
        .err();

    assert_eq!(
        refused.as_ref().map(|one| one.code),
        Some(OFFLINE_INSTALL_UNANSWERED)
    );
    let offering = refused.is_some_and(|one| {
        let mut remedies = one.remedies.iter();
        remedies.any(|remedy| remedy.detail.as_deref() == Some("lemonfiber up"))
    });
    assert!(offering, "it names what offers the install");
    assert!(!started(&serving, "audiobookshelf"));
}

/// The part [`up`] offers by its form.
const PART: &str = "jellyfin";

/// [`cut_short`] for [`PART`], whose engine holds its adapter alone.
fn answered_by_its_adapter(name: &str) -> Ctx {
    let mut ctx = cut_short(name, PART, &refusing(None));
    ctx.seams.engine = Arc::new(
        Reporting::holding(&["jellyfin-adapter"], Lifecycle::Running, Health::Healthy)
            .publishing(&[("jellyfin-adapter", "127.0.0.1", 8080)]),
    );
    ctx
}

/// An install made over one that was cut off and that holds leaves nothing cut off.
#[tokio::test]
async fn an_install_made_over_one_cut_off_settles_it() {
    let ctx = answered_by_its_adapter("cut-short-made");
    let offer = up(&ctx, None).await.ok().and_then(yes);
    assert!(offer.is_some());

    let made = up(&ctx, offer).await;

    assert_eq!(counted(reading(&ctx).await), Some(1), "{made:?}");
    assert!(unfinished(&ctx).is_empty(), "{made:?}");
}

/// **An install made over one that was cut off and put back leaves the first cut off still**: what
/// that one made is here yet, so nothing starts the stack's own service over it and the install is
/// offered again.
#[tokio::test]
async fn an_install_put_back_over_one_cut_off_is_offered_again() {
    let ctx = answered_by_its_adapter("cut-short-put-back");
    let offer = up(&ctx, None).await.ok().and_then(yes);
    assert!(offer.is_some());
    let silent = ctx.clone().with_http(Fake::silent());

    let made = up(&silent, offer).await;

    let code = made.err().map(|problem| problem.code);
    assert_eq!(code, Some(OFFLINE_INSTALL_UNHELD));
    assert!(unfinished(&ctx).contains(PART));
    assert!(!Ran::here(&ctx).await.has_run(PART));
    let again = up(&ctx, None).await;
    let offers = again.as_ref().is_ok_and(|one| {
        let mut installs = one.installing.iter();
        installs.any(|install| install.plugin == PART)
    });
    assert!(offers, "{again:?}");
}

/// A record that cannot be set aside, or kept again, is said so.
#[cfg(unix)]
#[test]
fn a_record_that_cannot_be_moved_is_said() {
    use crate::settings::before::{kept_again, record_of, set_aside};
    use std::os::unix::fs::PermissionsExt as _;
    let ctx = cut_short("cut-short-unmoved", "seerr", &watching());
    let at = record_of(&ctx, "seerr").unwrap_or_default();
    let beside = at.parent().map(Path::to_path_buf).unwrap_or_default();
    let allow =
        |mode| std::fs::set_permissions(&beside, std::fs::Permissions::from_mode(mode)).is_ok();

    assert!(allow(0o500));
    let kept = set_aside(&ctx, "seerr");
    assert!(allow(0o700));
    assert!(kept.is_err());
    assert!(set_aside(&ctx, "seerr").is_ok());
    assert!(allow(0o500));
    let again = kept_again(&ctx, &|_| false);
    assert!(allow(0o700));

    let left = crate::app::plugins::reversing::unkept(&carried("seerr"), again);
    assert!(left.is_some_and(|one| one.target == "seerr"));
    assert!(!at.exists());
    assert!(kept_again(&ctx, &|_| false).is_ok());
    assert!(at.exists());
}

/// A record set aside is not kept again while an install of its plugin that has begun is about to
/// keep its own.
#[test]
fn a_record_set_aside_stays_so_while_an_install_of_its_plugin_runs() {
    use crate::settings::before::{kept_again, record_of, set_aside};
    let ctx = cut_short("cut-short-aside", "seerr", &watching());
    let at = record_of(&ctx, "seerr").unwrap_or_default();
    assert!(set_aside(&ctx, "seerr").is_ok());

    assert!(kept_again(&ctx, &|plugin| plugin == "seerr").is_ok());
    assert!(!at.exists());

    assert!(kept_again(&ctx, &|_| false).is_ok());
    assert!(at.exists());
}
