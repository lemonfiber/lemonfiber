use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use lemonfiber_fixtures::proving::Proving;

use crate::app::{Ctx, Entered};
use crate::config::paths::{JOURNAL, SECRETS, SETTINGS};
use crate::error::codes::cred::{GIVEN_REJECTED, GIVEN_UNANSWERED};
use crate::error::codes::setting::{
    A_SECRET, HALF_A_LOGIN, NO_SUCH_SECRET, UNWRITABLE_SECRET, UNWRITABLE_VALUE,
};
use crate::error::Problem;
use crate::model::{SettingChange, SettingsReport};
use crate::settings::changing::Asked;
use crate::settings::run::changed;
use crate::settings::trying::tests::dialling;
use crate::settings::Stores;
use crate::test_support::{given_secret, guard, settings_recorded};

const PROVIDER: &str = "gluetun:provider";
const KEY: &str = "gluetun:wireguard-key";
const USER: &str = "gluetun:openvpn-user";
const PASSWORD: &str = "gluetun:openvpn-password";
const VALUE: &str = "a-key-for-the-test";

/// What a machine that signs in to a provider holds as [`KEY`].
const HELD: &str = "given";

/// A machine signed in to a `WireGuard` provider, its engine answering a try as `came_to`.
fn signed_in(name: &str, came_to: &str) -> (Ctx, Arc<Proving>) {
    let (ctx, program) = dialling(
        &format!("login-{name}"),
        Proving::exited(0, &format!("{came_to}\n")),
    );
    given_secret(&ctx, guard::PLUGIN, guard::WIREGUARD_KEY);
    (ctx, program)
}

/// What moving each of `settings` and giving each of `secrets` in one act answers.
async fn asking(
    ctx: &Ctx,
    settings: &[(&str, &str)],
    secrets: &[(&str, Option<&str>)],
    agreement: Option<&str>,
) -> Result<SettingsReport, Box<Problem>> {
    let entered: Vec<(&str, Option<Entered>)> = secrets
        .iter()
        .map(|(name, value)| (*name, value.map(|value| Entered::new(value.to_owned()))))
        .collect();
    changed(
        ctx,
        &Asked {
            changing: settings
                .iter()
                .map(|(setting, value)| (*setting, Some(*value)))
                .collect(),
            secrets: entered
                .iter()
                .map(|(name, value)| (*name, value.as_ref()))
                .collect(),
            agreement,
        },
    )
    .await
}

/// The change `report` says.
fn change(report: Result<SettingsReport, Box<Problem>>) -> Option<SettingChange> {
    report.ok()?.change
}

/// What answering the offer of that act comes to.
async fn answered(
    ctx: &Ctx,
    settings: &[(&str, &str)],
    secrets: &[(&str, Option<&str>)],
) -> Result<SettingsReport, Box<Problem>> {
    let named: Vec<(&str, Option<&str>)> = secrets.iter().map(|(name, _)| (*name, None)).collect();
    let offer = asking(ctx, settings, &named, None)
        .await?
        .change
        .map(|change| change.agreement);
    asking(ctx, settings, secrets, offer.as_deref()).await
}

/// What `ctx` holds as its provider and as [`KEY`].
fn holds(ctx: &Ctx) -> (Option<String>, Option<String>) {
    let stores = Stores::of(ctx);
    (
        stores.settings.value(PROVIDER).map(str::to_owned),
        stores.secrets.value(KEY).map(str::to_owned),
    )
}

/// `provider` and `key`, as [`holds`] answers them.
fn both(provider: &str, key: &str) -> (Option<String>, Option<String>) {
    (Some(provider.to_owned()), Some(key.to_owned()))
}

/// The store `file` of `ctx`.
fn store(ctx: &Ctx, file: &str) -> PathBuf {
    ctx.settings
        .env_file
        .as_deref()
        .map(|env| env.with_file_name(file))
        .unwrap_or_default()
}

/// How often the engine was asked to try a login.
fn tries(program: &Proving) -> usize {
    program
        .asked()
        .iter()
        .filter(|run| run.args.first().is_some_and(|word| word == "try"))
        .count()
}

#[tokio::test]
async fn a_provider_and_its_key_are_offered_untried_then_tried_and_kept_together() {
    let (ctx, program) = signed_in("together", "taken 203.0.113.7");

    let offered = change(asking(&ctx, &[(PROVIDER, "ivpn")], &[(KEY, None)], None).await);

    assert!(offered.is_some_and(|change| {
        !change.applied
            && change.secrets == [KEY]
            && change.tried.is_some_and(|said| {
                said.contains("would be tried first") && said.contains("up to 2 minutes")
            })
    }));
    assert_eq!(tries(&program), 0);
    assert_eq!(holds(&ctx), both("mullvad", HELD));

    let report = answered(&ctx, &[(PROVIDER, "ivpn")], &[(KEY, Some(VALUE))]).await;

    let written = format!("{report:?}");
    assert!(!written.contains(VALUE), "{written}");
    let made = change(report);
    assert!(made.is_some_and(|change| {
        change.applied
            && change.tried.as_deref() == Some("the tunnel opened, and comes out at 203.0.113.7")
    }));
    assert_eq!(tries(&program), 1);
    let handed = program
        .asked()
        .into_iter()
        .filter_map(|run| run.handed)
        .map(|handed| String::from_utf8_lossy(handed.bytes()).into_owned())
        .collect::<String>();
    assert!(handed.contains("VPN_SERVICE_PROVIDER=ivpn\0"));
    assert!(handed.contains(&format!("WIREGUARD_PRIVATE_KEY={VALUE}\0")));
    assert_eq!(holds(&ctx), both("ivpn", VALUE));
}

/// One undo puts back the provider and the key, and a login that opens nothing moves neither.
#[tokio::test]
async fn one_undo_puts_all_of_it_back_and_a_login_that_fails_moves_none_of_it() {
    let (ctx, _) = signed_in("undone", "taken");
    let made = answered(&ctx, &[(PROVIDER, "ivpn")], &[(KEY, Some(VALUE))]).await;
    assert!(made.is_ok(), "{made:?}");

    let last = crate::app::recover::journal_at(&store(&ctx, JOURNAL))
        .ok()
        .and_then(|journal| journal.changes().last().map(|change| change.at));
    assert!(last.is_some());
    let undone = crate::app::putting_back::undo(&ctx, last).await;

    assert!(undone.is_ok(), "{undone:?}");
    assert_eq!(holds(&ctx), both("mullvad", HELD));

    for (came_to, code) in [
        ("refused", GIVEN_REJECTED),
        ("silent: nothing came", GIVEN_UNANSWERED),
    ] {
        let (ctx, _) = signed_in("failed", came_to);
        let problem = answered(&ctx, &[(PROVIDER, "ivpn")], &[(KEY, Some(VALUE))])
            .await
            .err();
        assert_eq!(problem.map(|one| one.code), Some(code));
        assert_eq!(holds(&ctx), both("mullvad", HELD));
    }
}

/// A provider and its key are kept only with what the key was tried with.
#[tokio::test]
async fn a_change_whose_login_was_tried_with_other_settings_is_refused_whole() {
    use crate::error::codes::setting::SETTINGS_MOVED;
    use crate::settings::changing::{carried_out, tried};
    let (ctx, _) = signed_in("retried", "taken");
    let value = Entered::new(VALUE.to_owned());
    let offer = change(asking(&ctx, &[(PROVIDER, "ivpn")], &[(KEY, None)], None).await)
        .map(|change| change.agreement);
    let asked = Asked {
        changing: BTreeMap::from([(PROVIDER, Some("ivpn"))]),
        secrets: BTreeMap::from([(KEY, Some(&value))]),
        agreement: offer.as_deref(),
    };
    let held = tried(&ctx, &asked).await.ok().flatten();
    assert!(held.is_some());

    settings_recorded(&ctx, &[("gluetun:countries", "Belgium")]);
    let refused = carried_out(&ctx, &asked, held.as_ref()).await.err();

    assert_eq!(refused.map(|one| one.code), Some(SETTINGS_MOVED));
    assert_eq!(holds(&ctx), both("mullvad", HELD));
}

/// An answer to another offer than the one standing tries nothing.
#[tokio::test]
async fn an_answer_to_an_offer_that_moved_is_refused_before_the_login_is_tried() {
    use crate::error::codes::setting::SETTINGS_MOVED;
    let (ctx, program) = signed_in("stale", "taken");

    let stale = asking(
        &ctx,
        &[(PROVIDER, "ivpn")],
        &[(KEY, Some(VALUE))],
        Some("0-0-0-0-0-0-0"),
    )
    .await;

    assert_eq!(stale.err().map(|one| one.code), Some(SETTINGS_MOVED));
    let alone = asking(&ctx, &[], &[(KEY, Some(VALUE))], Some("0")).await;
    assert!(alone.err().is_some_and(|one| one
        .summary
        .ends_with(&format!("a different reading of {KEY}"))));
    assert_eq!(tries(&program), 0);
}

/// Cut off between the two stores, every reading answers the whole of the act, and the next
/// change to a setting writes it into the store it belongs in without undoing it.
#[tokio::test]
async fn an_act_cut_off_between_the_two_stores_is_read_whole_and_finished_by_the_next() {
    let (ctx, _) = signed_in("cut", "taken");
    let settings = store(&ctx, SETTINGS);
    let before = std::fs::read_to_string(&settings).unwrap_or_default();
    let value = Entered::new(VALUE.to_owned());

    let kept = super::kept_moving(
        &store(&ctx, SECRETS),
        &[super::Keeping {
            name: KEY,
            value: value.as_str(),
            from: super::Source::Operator,
            at: 1,
        }],
        &BTreeMap::from([
            (PROVIDER.to_owned(), Some("ivpn".to_owned())),
            ("gluetun:addresses".to_owned(), None),
        ]),
        ctx.seams.random.as_ref(),
        &|_| Ok(()),
    );

    assert!(kept.is_ok());
    assert_eq!(
        std::fs::read_to_string(&settings).unwrap_or_default(),
        before
    );
    assert_eq!(holds(&ctx), both("ivpn", VALUE));
    let cleared = |ctx: &Ctx| {
        Stores::of(ctx)
            .settings
            .value("gluetun:addresses")
            .is_none()
    };
    assert!(cleared(&ctx));

    settings_recorded(&ctx, &[(PROVIDER, "nordvpn")]);

    assert_eq!(holds(&ctx), both("nordvpn", VALUE));
    assert!(cleared(&ctx));
    assert!(Stores::of(&ctx).secrets.moving().is_empty());
}

/// An act cut off before its one write has kept nothing.
#[tokio::test]
async fn an_act_whose_journal_cannot_be_written_keeps_nothing() {
    let (ctx, _) = signed_in("unjournalled", "taken");
    let value = Entered::new(VALUE.to_owned());
    let env = ctx.settings.env_file.clone().unwrap_or_default();

    let kept = super::kept(
        &ctx,
        &env,
        (
            &BTreeMap::from([(KEY, &value)]),
            &BTreeMap::from([(PROVIDER, Some("ivpn"))]),
        ),
        &|_| Err(crate::config::store::Failure::Nowhere),
    );

    assert!(kept.is_err());
    assert_eq!(holds(&ctx), both("mullvad", HELD));
}

/// The provider alone is refused while a login for the one before it is held, with the command
/// that takes both, its value quoted where the shell would part it.
#[tokio::test]
async fn a_provider_alone_is_refused_with_the_command_that_takes_its_login_too() {
    let (ctx, program) = signed_in("alone", "taken");

    let problem = asking(&ctx, &[(PROVIDER, "ivpn")], &[], None).await.err();

    assert_eq!(problem.as_ref().map(|one| one.code), Some(HALF_A_LOGIN));
    let said = format!("{:?}", problem.map(|one| one.remedies));
    assert!(
        said.contains(&format!("lemonfiber settings set {PROVIDER}=ivpn {KEY}")),
        "{said}"
    );
    let moved = [
        ("gluetun:vpn-type", "openvpn"),
        (PROVIDER, "private internet access"),
    ];
    let said = format!("{:?}", asking(&ctx, &moved, &[], None).await.err());
    assert!(
        said.contains(USER) && said.contains(PASSWORD) && !said.contains(KEY),
        "{said}"
    );
    assert!(!said.contains("=private internet access gluetun"), "{said}");
    assert_eq!(tries(&program), 0);
    assert_eq!(holds(&ctx), both("mullvad", HELD));
}

/// A provider given where none was, and any other setting of the guard, take no login.
#[tokio::test]
async fn a_change_that_leaves_no_provider_takes_no_login() {
    let (ctx, _) = signed_in("others", "taken");
    let countries = asking(&ctx, &[("gluetun:countries", "Belgium")], &[], None).await;
    assert!(countries.is_ok(), "{countries:?}");
    settings_recorded(&ctx, &[(PROVIDER, "")]);
    let first = asking(&ctx, &[(PROVIDER, "ivpn")], &[], None).await;
    assert!(first.is_ok(), "{first:?}");
}

#[tokio::test]
async fn half_a_login_is_refused_naming_both_parts_before_it_is_offered() {
    let (ctx, program) = signed_in("half", "taken");
    let moved = [("gluetun:vpn-type", "openvpn"), (PROVIDER, "privado")];

    let problem = asking(&ctx, &moved, &[(USER, None)], None).await.err();

    assert_eq!(problem.as_ref().map(|one| one.code), Some(HALF_A_LOGIN));
    let said = format!("{problem:?}");
    assert!(
        said.contains(&format!(
            "{PROVIDER}=privado gluetun:vpn-type=openvpn {USER} {PASSWORD}"
        )),
        "{said}"
    );
    assert_eq!(tries(&program), 0);
}

/// Only the parts of the login are given by name: a setting wants its value, a secret of
/// something else its own act, and a name nothing reads is refused as one.
#[tokio::test]
async fn a_name_that_is_no_part_of_the_login_is_refused_as_what_it_is() {
    let (ctx, _) = signed_in("other", "taken");
    for (name, code) in [
        ("gluetun:countries", UNWRITABLE_VALUE),
        (USER, A_SECRET),
        ("gluetun:nothing", NO_SUCH_SECRET),
    ] {
        let problem = asking(&ctx, &[], &[(name, None)], None).await.err();
        assert_eq!(problem.map(|one| one.code), Some(code), "{name}");
    }
}

/// A value typed beside a secret's name is refused before anything else, and never repeated.
#[tokio::test]
async fn a_value_given_beside_a_secrets_name_is_refused_and_not_repeated() {
    let (ctx, program) = signed_in("typed", "taken");

    let problem = asking(&ctx, &[(KEY, VALUE)], &[], None).await.err();

    assert_eq!(problem.as_ref().map(|one| one.code), Some(A_SECRET));
    let said = format!("{problem:?}");
    assert!(said.contains("shell's history"), "{said}");
    assert!(!said.contains(VALUE), "{said}");
    assert_eq!(tries(&program), 0);
}

#[tokio::test]
async fn an_answer_without_a_value_or_with_one_of_several_lines_tries_nothing() {
    let (ctx, program) = signed_in("unvalued", "taken");
    for value in [None, Some(""), Some("two\nlines")] {
        let problem = answered(&ctx, &[], &[(KEY, value)]).await.err();
        assert_eq!(problem.map(|one| one.code), Some(UNWRITABLE_SECRET));
    }
    assert_eq!(tries(&program), 0);
    assert_eq!(holds(&ctx), both("mullvad", HELD));
}
