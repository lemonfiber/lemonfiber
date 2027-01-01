//! One run at a time serves the listener, each other taking it over once it is let go of.

use std::net::Ipv4Addr;
use std::time::Duration;

use super::super::acting::served;
use super::super::drawing::{Drawing, prepared};
use super::super::record::{self, Holder};
use super::super::tests::{GATEWAY, Ports, desktop, given, keep, kept, machine};
use super::super::{Door, Keeping, opening};
use super::{LET_GO, LOOK, Look, Standing, WAKE, looked};
use crate::app::Ctx;
use crate::platform::Environment;

/// Long enough for a run that keeps it served to look twice.
const TWO_LOOKS: Duration = Duration::from_secs(5);

/// `ctx` with a port drawn and the listener wanted.
async fn wanting(ctx: &Ctx) -> u16 {
    assert_eq!(prepared(ctx, Drawing::Afresh).await, Ok(true));
    kept(ctx).port.unwrap_or_default()
}

#[tokio::test]
async fn nothing_is_opened_where_nothing_needs_it_and_it_is_closed_once_nothing_does() {
    let (ctx, ports) = desktop("unneeded");
    let mut standing = Standing::default();
    assert_eq!(
        looked(&ctx, Holder::Metrics, &mut standing, true).await,
        Look::Unwanted
    );
    assert!(ports.ours().is_empty());

    let port = wanting(&ctx).await;
    let at = (Ipv4Addr::LOCALHOST, port).into();
    assert_eq!(
        looked(&ctx, Holder::Metrics, &mut standing, true).await,
        Look::Here(at)
    );
    assert_eq!(ports.ours(), vec![at]);
    assert_eq!(
        looked(&ctx, Holder::Metrics, &mut standing, true).await,
        Look::Here(at)
    );
    assert_eq!(
        ports.ever(),
        (1, 1),
        "a wake that changes nothing opens nothing"
    );

    keep(&ctx, &mut |kept| kept.wanted = false);
    assert_eq!(
        looked(&ctx, Holder::Metrics, &mut standing, false).await,
        Look::Unwanted
    );
    assert!(ports.ours().is_empty());
}

/// Two runs: the second serves nothing while the first does, says so, and takes over on the
/// same port once the first ends.
#[tokio::test]
async fn one_run_serves_it_and_another_takes_over_on_the_same_port() {
    let (ctx, ports) = desktop("one-owner");
    let port = wanting(&ctx).await;
    let at = (Ipv4Addr::LOCALHOST, port).into();
    let (mut console, mut job) = (Standing::default(), Standing::default());

    let first = looked(&ctx, Holder::Console, &mut console, true).await;
    let second = looked(&ctx, Holder::Metrics, &mut job, true).await;
    assert_eq!((first, second), (Look::Here(at), Look::Elsewhere));
    assert!(super::line(&ctx, &Look::Elsewhere).is_some_and(|line| line.contains("lemonfiber ui")));

    drop(console);
    assert_eq!(
        looked(&ctx, Holder::Metrics, &mut job, false).await,
        Look::Here(at)
    );
    assert_eq!(kept(&ctx).by, Some(Holder::Metrics));
    assert_eq!(kept(&ctx).port, Some(port));
    assert_eq!(ports.ever(), (1, 2));
}

/// The act and the job that wake in the same moment: exactly one serves, neither draws
/// another port, and the job serves once the act has let go.
#[tokio::test(start_paused = true)]
async fn an_act_and_a_job_waking_together_never_both_serve_and_the_job_follows() {
    for order in ["act-first", "job-first"] {
        let (ctx, ports) = desktop(&format!("together-{order}"));
        let port = wanting(&ctx).await;
        let job = (order == "job-first").then(|| Keeping::beside(ctx.clone(), Holder::Metrics));
        let act = served(&ctx).await;
        let job = job.unwrap_or_else(|| Keeping::beside(ctx.clone(), Holder::Metrics));
        assert!(act.is_ok(), "{order}");
        tokio::time::sleep(TWO_LOOKS).await;
        assert_eq!(ports.ours().len(), 1, "{order}");

        drop(act);
        tokio::time::sleep(TWO_LOOKS).await;
        assert_eq!(ports.ours(), vec![(Ipv4Addr::LOCALHOST, port).into()]);
        assert_eq!(ports.ever().0, 1, "{order}: never two at once");
        assert_eq!(kept(&ctx).port, Some(port), "{order}");
        assert_eq!(kept(&ctx).by, Some(Holder::Metrics), "{order}");
        drop(job);
    }
}

/// A port still held as its last run ends is waited out, and is said to be another
/// program's only once it has stayed held: then nothing is served and no fence stays open
/// to it.
#[tokio::test(start_paused = true)]
async fn a_port_still_held_is_waited_out_before_it_is_another_programs() {
    let (ctx, ports) = desktop("still-held");
    let port = wanting(&ctx).await;
    keep(&ctx, &mut |kept| {
        kept.served = Some((Ipv4Addr::LOCALHOST, port).into());
    });
    ports.taken_by_another(port);
    let mut standing = Standing::default();

    assert_eq!(
        looked(&ctx, Holder::Metrics, &mut standing, true).await,
        Look::Waiting
    );
    assert!(opening(&ctx).is_ok());
    ports.let_go(port);
    assert!(matches!(
        looked(&ctx, Holder::Metrics, &mut standing, false).await,
        Look::Here(_)
    ));

    drop(standing);
    ports.taken_by_another(port);
    let mut standing = Standing::default();
    let _ = looked(&ctx, Holder::Metrics, &mut standing, true).await;
    tokio::time::sleep(LET_GO).await;
    let look = looked(&ctx, Holder::Metrics, &mut standing, false).await;
    assert!(
        matches!(&look, Look::Refused(why) if why.contains("another program")),
        "{look:?}"
    );
    assert!(opening(&ctx).is_err_and(|why| why.contains("another program")));
    assert_eq!(kept(&ctx).port, Some(port));
}

/// The port an act draws afresh is served by the run that holds the listener at its next
/// look.
#[tokio::test(start_paused = true)]
async fn the_run_that_serves_it_goes_by_what_is_kept() {
    let (ctx, ports) = desktop("follows");
    wanting(&ctx).await;
    let _job = Keeping::beside(ctx.clone(), Holder::Metrics);
    tokio::time::sleep(LOOK).await;
    let moved = 31_000;
    keep(&ctx, &mut |kept| kept.port = Some(moved));
    tokio::time::sleep(TWO_LOOKS).await;

    assert_eq!(ports.ours(), vec![(Ipv4Addr::LOCALHOST, moved).into()]);
    assert_eq!(ports.ever().0, 1);
}

/// On Linux the address may not be there yet at a login: it is served once it is.
#[tokio::test(start_paused = true)]
async fn an_address_not_there_yet_is_tried_again_until_it_is() {
    let ports = Ports::default();
    let ctx = machine("login", Environment::LinuxNative, given(), &ports);
    let port = wanting(&ctx).await;
    ports.astray(true);
    let _job = Keeping::beside(ctx.clone(), Holder::Metrics);
    tokio::time::sleep(TWO_LOOKS).await;
    assert!(ports.ours().is_empty());
    assert!(
        kept(&ctx)
            .refused
            .is_some_and(|why| why.contains("not an address of this machine"))
    );

    ports.astray(false);
    tokio::time::sleep(TWO_LOOKS).await;
    assert_eq!(ports.ours(), vec![(GATEWAY, port).into()]);
    assert_eq!(kept(&ctx).refused, None);
}

/// A run that cannot serve, a rehearsal and a run keeping nothing serve nowhere.
#[tokio::test(start_paused = true)]
async fn a_run_that_may_not_serve_does_not() {
    let (ctx, ports) = desktop("may-not");
    wanting(&ctx).await;
    let nowhere = ctx
        .clone()
        .with_listening(std::sync::Arc::new(super::super::Nowhere));
    let _rehearsal = Keeping::beside(ctx.clone().rehearsing(), Holder::Console);
    let _unable = Keeping::beside(nowhere, Holder::Metrics);
    tokio::time::sleep(TWO_LOOKS).await;
    assert!(ports.ours().is_empty());
    assert_eq!(ports.ever(), (0, 0));
}

/// A certificate replaced is presented at the next wake, and one that cannot be read closes
/// the listener.
#[tokio::test]
async fn what_it_presents_follows_the_certificate_kept() {
    let (ctx, ports) = desktop("certificate");
    wanting(&ctx).await;
    let mut standing = Standing::default();
    let _ = looked(&ctx, Holder::Metrics, &mut standing, true).await;
    let directory = ctx.settings.companion.clone().unwrap_or_default();
    assert!(crate::certificate::replaced(ctx.seams.confined.as_ref(), &directory).is_ok());
    assert!(matches!(
        looked(&ctx, Holder::Metrics, &mut standing, true).await,
        Look::Here(_)
    ));
    assert_eq!(ports.ever(), (1, 2));

    let certificate = directory.join(crate::certificate::own().certificate);
    let _ = std::fs::write(certificate, "half");
    assert!(matches!(
        looked(&ctx, Holder::Metrics, &mut standing, true).await,
        Look::Refused(_)
    ));
    assert!(ports.ours().is_empty());
}

#[test]
fn each_change_worth_saying_is_said() {
    let (ctx, _ports) = desktop("said");
    let at = (Ipv4Addr::LOCALHOST, 20_001).into();
    assert!(super::line(&ctx, &Look::Here(at)).is_some_and(|line| line.contains("20001")));
    assert!(
        super::line(&ctx, &Look::Refused("why".to_owned()))
            .is_some_and(|line| line.ends_with("why"))
    );
    assert_eq!(super::line(&ctx, &Look::Unwanted), None);
    keep(&ctx, &mut |kept| kept.by = Some(Holder::Act));
    assert!(
        super::line(&ctx, &Look::Elsewhere)
            .is_some_and(|line| line.contains("another lemonfiber command"))
    );
    keep(&ctx, &mut |kept| kept.by = Some(Holder::Metrics));
    assert!(
        super::line(&ctx, &Look::Elsewhere).is_some_and(|line| line.contains("metrics scrape"))
    );
}

/// What the run that keeps it served asks at each wake: a stack that needs it no more has
/// it closed, unless an act is having it served, and one whose record will not read changes
/// nothing.
#[tokio::test(start_paused = true)]
async fn a_wake_takes_back_what_nothing_needs_but_not_from_under_an_act() {
    let ports = Ports::default();
    let mut ctx = machine("waking", Environment::MacOs, given(), &ports);
    ctx.stack = crate::test_support::stack();
    wanting(&ctx).await;
    let act = served(&ctx).await;
    assert!(act.is_ok());
    super::reconsidered(&ctx, false).await;
    assert!(kept(&ctx).wanted);
    drop(act);
    super::reconsidered(&ctx, false).await;
    assert!(!kept(&ctx).wanted);

    let path = record::at(&ctx).unwrap_or_default();
    let _ = std::fs::write(&path, "not a record");
    super::reconsidered(&ctx, false).await;
    assert_eq!(
        std::fs::read_to_string(&path).ok().as_deref(),
        Some("not a record")
    );
    let mut standing = Standing::default();
    assert!(matches!(
        looked(&ctx, Holder::Metrics, &mut standing, false).await,
        Look::Refused(_)
    ));
}

/// A machine with a renderer installed, whose settings are read again beneath the directory
/// its environment file is in.
fn drawing(named: &str, ports: &Ports) -> Ctx {
    let mut ctx = machine(named, Environment::LinuxNative, given(), ports);
    ctx.stack = crate::test_support::stack();
    let mut register = crate::plugin::Register::empty();
    let drawing = crate::test_support::contracted("drawing", "drawer", "metrics.render");
    let _ = register.record(drawing);
    let path = record::at(&ctx).unwrap_or_default();
    assert!(
        std::fs::write(
            path.with_file_name(crate::config::paths::PLUGINS),
            register.to_json().unwrap_or_default(),
        )
        .is_ok()
    );
    let dir = path.parent().unwrap_or(&path);
    let paths = crate::config::paths::Paths::at(dir, dir);
    ctx.surrounded_by(crate::config::Surroundings {
        paths: Some(paths),
        ..crate::config::Surroundings::default()
    })
}

/// A renderer installed by a run that settled nothing has a port drawn and the listener served
/// at the next wake, and the address the engine gives asked again where it was astray.
#[tokio::test(start_paused = true)]
async fn a_wake_has_it_served_where_something_installed_needs_it() {
    let ports = Ports::default();
    let ctx = drawing("needing", &ports);

    let job = Keeping::beside(ctx.clone(), Holder::Metrics);
    tokio::time::sleep(LOOK).await;
    let port = kept(&ctx).port.unwrap_or_default();
    assert_eq!(ports.ours(), vec![(GATEWAY, port).into()]);
    drop(job);

    keep(&ctx, &mut |kept| {
        kept.gateway = Some(Ipv4Addr::new(172, 18, 0, 1));
    });
    super::reconsidered(&ctx, false).await;
    assert_ne!(kept(&ctx).gateway, Some(GATEWAY));
    super::reconsidered(&ctx, true).await;
    assert_eq!(kept(&ctx).gateway, Some(GATEWAY));
    assert_eq!(kept(&ctx).port, Some(port));
}

/// The run that keeps it served closes it at its next look once nothing needs it, and serves
/// nothing where no port is drawn, saying why.
#[tokio::test(start_paused = true)]
async fn the_run_that_serves_it_closes_it_once_it_is_not_wanted_or_has_no_port() {
    let (ctx, ports) = desktop("closed");
    wanting(&ctx).await;
    let _job = Keeping::beside(ctx.clone(), Holder::Metrics);
    tokio::time::sleep(LOOK).await;
    assert_eq!(ports.ours().len(), 1);
    keep(&ctx, &mut |kept| kept.wanted = false);
    tokio::time::sleep(TWO_LOOKS).await;
    assert!(ports.ours().is_empty());

    keep(&ctx, &mut |kept| {
        kept.wanted = true;
        kept.port = None;
    });
    let look = looked(&ctx, Holder::Act, &mut Standing::default(), false).await;
    assert!(
        matches!(&look, Look::Refused(why) if why.contains("no port is drawn")),
        "{look:?}"
    );
}

/// The environment file of `ctx`.
fn env_file(ctx: &Ctx) -> std::path::PathBuf {
    ctx.settings.env_file.clone().unwrap_or_default()
}

/// Leave the environment file of `ctx` there, and nothing a read of it can answer.
fn unreadable(ctx: &Ctx) {
    let _ = std::fs::remove_file(env_file(ctx));
    assert!(std::fs::create_dir_all(env_file(ctx)).is_ok());
}

/// Long enough for a run that keeps it served to wake again and look.
const PAST_A_WAKE: Duration = WAKE.saturating_add(TWO_LOOKS);

/// What needs it, left alone by a setting written while the run goes on, needs it no longer
/// at the next wake.
#[tokio::test(start_paused = true)]
async fn a_wake_goes_by_the_settings_as_they_stand_at_it() {
    let ports = Ports::default();
    let ctx = drawing("afresh", &ports);
    let _job = Keeping::beside(ctx.clone(), Holder::Metrics);
    tokio::time::sleep(LOOK).await;
    assert_eq!(ports.ours().len(), 1);

    let line = "LEMONFIBER_UNMANAGED=drawer=I look after it\n";
    assert!(std::fs::write(env_file(&ctx), line).is_ok());
    tokio::time::sleep(PAST_A_WAKE).await;

    assert!(ports.ours().is_empty());
    assert!(!kept(&ctx).wanted);
}

#[tokio::test(start_paused = true)]
async fn a_wake_that_cannot_read_the_settings_leaves_it_served() {
    let ports = Ports::default();
    let ctx = drawing("afresh-unread", &ports);
    let _job = Keeping::beside(ctx.clone(), Holder::Metrics);
    tokio::time::sleep(LOOK).await;
    let served = ports.ours();
    assert_eq!(served.len(), 1);

    unreadable(&ctx);
    tokio::time::sleep(PAST_A_WAKE).await;

    assert_eq!(ports.ours(), served);
    assert!(kept(&ctx).wanted);
}

/// While the settings cannot be read, a request with a key that opens the door is answered
/// with that, and a key taken out of its file opens it no more.
#[tokio::test]
async fn a_key_taken_away_opens_nothing_while_the_settings_cannot_be_read() {
    let ports = Ports::default();
    let ctx = drawing("afresh-key", &ports);
    let key = crate::notify::events::minted(&ctx, "sonarr").unwrap_or_default();
    unreadable(&ctx);
    let telling = || {
        crate::app::Command::Surface(crate::app::Surfacing::Told(
            crate::notify::events::Telling {
                presented: key.clone(),
                event: crate::notify::events::Event {
                    event: crate::notify::events::Happened::Failed,
                    reference: None,
                    name: "A series".to_owned(),
                    reason: None,
                    cleared: false,
                },
                from: None,
            },
        ))
    };

    assert!(Door::Telling.opens(&ctx, &key));
    let refused = crate::app::dispatch(telling(), &ctx).await.err();
    assert!(
        refused
            .as_ref()
            .is_some_and(|problem| problem.code == crate::error::codes::config::CONFIG_UNREADABLE),
        "{refused:?}"
    );

    let keys = env_file(&ctx).with_file_name(crate::config::paths::NOTIFY_EVENTS);
    assert!(std::fs::remove_file(keys).is_ok());
    assert!(!Door::Telling.opens(&ctx, &key));
}
