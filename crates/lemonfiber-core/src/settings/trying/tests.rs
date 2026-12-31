use std::sync::Arc;

use lemonfiber_fixtures::proving::Proving;
use lemonfiber_fixtures::pulled::Pulled;

use crate::app::{Ctx, Entered};
use crate::error::codes::cred::{GIVEN_REJECTED, GIVEN_UNANSWERED};
use crate::error::codes::setting::HALF_A_LOGIN;
use crate::error::Problem;
use crate::model::SettingsReport;
use crate::ports::program::{Joined, Ran, Unran};
use crate::settings::run::entered;
use crate::test_support::{
    a_context, env_without_password, given_secret, guard, settings_recorded,
};

const SECRET: &str = "gluetun:wireguard-key";

const VALUE: &str = "a-key-for-the-test";

/// What the secret store holds before a test enters another.
const HELD: &str = "given";

/// A machine whose guard dials a `WireGuard` provider, the engine answering a try as `came_to`,
/// with every run it was asked for.
pub(in crate::settings) fn dialling(
    name: &str,
    came_to: Result<Ran, Unran>,
) -> (Ctx, Arc<Proving>) {
    let program = Proving::commanded(
        vec![("program", Proving::exited(0, "held\n")), ("try", came_to)],
        Err(Unran::Unreachable {
            reason: "no engine in a test".to_owned(),
        }),
    );
    let env = env_without_password(&format!("trying-{name}"));
    let ctx = a_context()
        .engine(Arc::new(guard::running()))
        .settings(crate::config::Settings {
            env_file: Some(env.to_path_buf()),
            stack_dir: env.parent().map(|config| config.join("data").join("stack")),
            protocols: crate::config::Protocols::both(),
            ..crate::config::Settings::default()
        })
        .holding(env)
        .build()
        .with_images(Pulled::holding(Vec::new()))
        .with_program(program.clone());
    let ctx = guard::keyed(ctx);
    settings_recorded(&ctx, &guard::TUNNEL);
    (ctx, program)
}

/// What entering [`VALUE`] as `secret` on `ctx` answers.
async fn entering(ctx: &Ctx, secret: &str) -> Result<SettingsReport, Box<Problem>> {
    entered(ctx, secret, &Entered::new(VALUE.to_owned())).await
}

/// What the secret store of `ctx` holds as [`SECRET`].
fn kept(ctx: &Ctx) -> Option<String> {
    let secrets = crate::settings::Stores::of(ctx).secrets;
    secrets.value(SECRET).map(str::to_owned)
}

/// What the report of an entry says trying the value came to.
fn tried(report: Result<SettingsReport, Box<Problem>>) -> Option<String> {
    report.ok()?.entered?.tried
}

#[tokio::test]
async fn a_login_is_kept_once_the_tunnel_it_opens_answers_and_is_handed_over_unseen() {
    let (ctx, program) = dialling("taken", Proving::exited(0, "taken 203.0.113.7\n"));

    assert_eq!(
        tried(entering(&ctx, SECRET).await).as_deref(),
        Some("the tunnel opened, and comes out at 203.0.113.7")
    );

    assert_eq!(kept(&ctx).as_deref(), Some(VALUE));
    let asked = program.asked();
    let run = asked
        .iter()
        .find(|run| run.args.first().is_some_and(|word| word == "try"));
    let handed = run
        .and_then(|run| run.handed.as_ref())
        .map(|handed| String::from_utf8_lossy(handed.bytes()).into_owned())
        .unwrap_or_default();
    assert!(handed.contains(&format!("WIREGUARD_PRIVATE_KEY={VALUE}\0")));
    assert!(handed.contains("VPN_SERVICE_PROVIDER=mullvad\0"));
    assert!(!format!("{asked:?}").contains(VALUE));
    assert!(run.is_some_and(|run| {
        run.env.is_empty()
            && run.network == Joined::Outside
            && ["/run", "/etc/openvpn", "/gluetun/auth"]
                .iter()
                .all(|at| run.tmpfs.contains_key(*at))
            && run.cap_add.iter().any(|given| given == "NET_ADMIN")
    }));
}

#[tokio::test]
async fn a_login_that_is_held_is_replaced_by_one_that_opens_the_tunnel() {
    let (ctx, _) = dialling("replaced", Proving::exited(0, "taken\n"));
    given_secret(&ctx, guard::PLUGIN, guard::WIREGUARD_KEY);
    assert_eq!(kept(&ctx).as_deref(), Some(HELD));

    assert_eq!(
        tried(entering(&ctx, SECRET).await).as_deref(),
        Some("the tunnel opened")
    );

    assert_eq!(kept(&ctx).as_deref(), Some(VALUE));
}

/// A login that opened nothing leaves the one in force, and is called wrong only where the
/// provider refused it.
#[tokio::test]
async fn a_login_that_opens_no_tunnel_leaves_the_one_in_force() {
    let overran = Ok(Ran {
        ended: crate::ports::program::Ended::Overran,
        stdout: Vec::new(),
    });
    let gone = Err(Unran::Unreachable {
        reason: "no daemon".to_owned(),
    });
    for (name, came_to, code, detail) in [
        (
            "refused",
            Proving::exited(0, "refused\n"),
            GIVEN_REJECTED,
            None,
        ),
        (
            "silent",
            Proving::exited(0, "silent: nothing came\n"),
            GIVEN_UNANSWERED,
            Some("nothing came"),
        ),
        (
            "unread",
            Proving::exited(0, "what\n"),
            GIVEN_UNANSWERED,
            Some("did not say"),
        ),
        ("overran", overran, GIVEN_UNANSWERED, Some("did not say")),
        ("gone", gone, GIVEN_UNANSWERED, Some("no daemon")),
    ] {
        let (ctx, _) = dialling(name, came_to);
        given_secret(&ctx, guard::PLUGIN, guard::WIREGUARD_KEY);

        let problem = entering(&ctx, SECRET).await.err();

        assert_eq!(problem.as_ref().map(|one| one.code), Some(code), "{name}");
        let said = problem.and_then(|one| one.detail);
        assert!(
            detail.is_none_or(|wanted| said.is_some_and(|said| said.contains(wanted))),
            "{name}"
        );
        assert_eq!(kept(&ctx).as_deref(), Some(HELD), "{name}");
    }
}

/// A machine without the device a tunnel is made with is told so, and not that its login or its
/// images are at fault; to load it is said only where the engine runs on the machine itself.
#[tokio::test]
async fn a_machine_that_cannot_make_a_tunnel_is_told_what_it_lacks() {
    use crate::platform::Environment;
    for (environment, loads) in [
        (Environment::LinuxNative, true),
        (Environment::MacOs, false),
        (Environment::Windows, false),
        (Environment::LinuxDesktop, false),
    ] {
        lacks_a_device(environment, loads).await;
    }
}

/// What is said where the engine of a machine in `environment` has no tunnel device, `loads`
/// saying whether it is told to load it.
async fn lacks_a_device(environment: crate::platform::Environment, loads: bool) {
    let refused = Err(Unran::Refused {
        reason: "error gathering device information while adding custom device \"/dev/net/tun\": \
                 no such file or directory"
            .to_owned(),
    });
    let (mut ctx, _) = dialling(&format!("no-device-{environment:?}"), refused);
    ctx.environment = environment;

    let problem = entering(&ctx, SECRET).await.err();

    assert_eq!(problem.as_ref().map(|one| one.code), Some(GIVEN_UNANSWERED));
    let said = format!("{:?}", problem.map(|one| one.remedies));
    assert!(said.contains("/dev/net/tun"), "{said}");
    assert_eq!(said.contains("modprobe tun"), loads, "{said}");
    assert_eq!(kept(&ctx), None);
}

/// A login is kept only with what it was tried with: where a setting of the guard moved while it
/// was tried, or nothing tried it, it is refused and nothing of it is kept.
#[tokio::test]
async fn a_login_is_kept_only_with_what_it_was_tried_with() {
    use crate::error::codes::setting::SETTINGS_MOVED;
    use crate::settings::entering::{carried_out, tried};
    let (ctx, _) = dialling("moved", Proving::exited(0, "taken\n"));
    let value = Entered::new(VALUE.to_owned());
    let held = tried(&ctx, SECRET, &value).await.ok().flatten();
    assert!(held.is_some());

    settings_recorded(&ctx, &[("gluetun:countries", "Belgium")]);
    for tried in [held.as_ref(), None] {
        let refused = carried_out(&ctx, SECRET, &value, tried).await.err();
        assert_eq!(refused.map(|one| one.code), Some(SETTINGS_MOVED));
    }
    assert_eq!(kept(&ctx), None);

    let held = tried(&ctx, SECRET, &value).await.ok().flatten();
    let made = carried_out(&ctx, SECRET, &value, held.as_ref()).await;
    assert!(made.is_ok(), "{made:?}");
    assert_eq!(kept(&ctx).as_deref(), Some(VALUE));
}

#[tokio::test]
async fn half_a_login_is_refused_naming_both_and_tries_nothing() {
    let (ctx, program) = dialling("half", Proving::exited(0, "taken\n"));
    settings_recorded(&ctx, &[("gluetun:vpn-type", "openvpn")]);

    let problem = entering(&ctx, "gluetun:openvpn-user").await.err();

    assert_eq!(problem.as_ref().map(|one| one.code), Some(HALF_A_LOGIN));
    assert!(problem.is_some_and(|one| {
        one.summary.contains("gluetun:openvpn-user")
            && one.summary.contains("gluetun:openvpn-password")
    }));
    assert_eq!(program.asked(), Vec::new());
}

/// Whoever has lemonfiber ask no address service enters a login all the same, and is told what
/// was not seen.
#[tokio::test]
async fn a_login_is_tried_asking_nobody_where_no_address_service_may_be_asked() {
    let (mut ctx, program) = dialling("unasked", Proving::exited(0, "taken\n"));
    ctx.settings.ip_echo = Vec::new();

    assert!(tried(entering(&ctx, SECRET).await).is_some_and(|said| {
        said.contains("took the login") && said.contains("was not checked")
    }));

    assert_eq!(kept(&ctx).as_deref(), Some(VALUE));
    let asked = program.asked();
    assert!(asked
        .iter()
        .any(|run| run.args.get(3).is_some_and(|word| word == "-")));
}

#[tokio::test]
async fn a_rehearsal_says_what_would_be_tried_and_whom_it_would_ask_and_tries_nothing() {
    let (mut ctx, program) = dialling("rehearsed", Proving::exited(0, "taken\n"));
    ctx.dry_run = true;
    let said = tried(entering(&ctx, SECRET).await);
    assert!(said
        .is_some_and(|said| said.contains("would be tried first") && said.contains("ifconfig.me")));

    ctx.settings.ip_echo = Vec::new();
    let said = tried(entering(&ctx, SECRET).await);
    assert!(said.is_some_and(|said| said.contains("nobody is asked")));

    assert_eq!(kept(&ctx), None);
    assert!(program
        .asked()
        .iter()
        .all(|run| run.args.first().is_some_and(|word| word != "try")));
}
