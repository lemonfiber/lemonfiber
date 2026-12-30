//! The password in force set again on a server that takes the one before it.

use lemonfiber_contract::wire::{Kind, Refusal, PROBLEM};
use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::passwords::{a_password, another_password};

use super::super::returned;
use super::*;
use crate::app::targets::{last_refused, refused_now, replaced_secret};
use crate::doctor::administrator::{Administrator, AdministratorCheck, OnRecord};
use crate::doctor::{Check, Verdict};
use crate::repair::Attempt;
use crate::test_support::media;

/// The password in force, unlike any word a sentence holds.
fn held() -> String {
    a_password()
}

/// The one before it.
fn earlier() -> String {
    another_password()
}

/// What a sign-in the server takes answers.
fn signed() -> Answer {
    Answer::reply(200, r#"{"id":"admin","token":"granted"}"#)
}

/// What a sign-in it does not take answers.
fn refuses() -> Answer {
    Answer::reply(200, "null")
}

/// What a server that will not say answers.
fn unsaid() -> Answer {
    media::refused(Kind::Unavailable)
}

/// The devices signed in as the administrator: lemonfiber's own, and `others`.
fn devices(others: &[&str]) -> Answer {
    let listed: Vec<serde_json::Value> = std::iter::once(&crate::PRODUCT)
        .chain(others)
        .map(|one| serde_json::json!({"device_id": one, "device": one, "client": "an app"}))
        .collect();
    Answer::reply(200, serde_json::Value::from(listed).to_string())
}

/// How a media server's adapter answers, each operation in turn.
struct Answers {
    signs_in: Vec<Answer>,
    replaces: Answer,
    stands: Answer,
    signed_in: Answer,
}

impl Default for Answers {
    /// A server that takes the earlier password, is given the one in force, and ends what
    /// was signed in.
    fn default() -> Self {
        Self {
            signs_in: vec![refuses(), signed(), refuses(), signed()],
            replaces: media::taken(),
            stands: Answer::reply(200, "false"),
            signed_in: devices(&[]),
        }
    }
}

/// A machine whose media server's administrator's password [`held`] replaced [`earlier`].
struct Machine {
    ctx: Ctx,
    server: MediaServer,
    project: PathBuf,
    asked: Arc<Fake>,
    heard: Arc<Heard>,
}

impl Machine {
    fn answering(name: &str, answers: Answers) -> Self {
        Self::holding(name, Some(&earlier()), answers)
    }

    /// The same machine, [`held`] having replaced `earlier` where there was one.
    fn holding(name: &str, earlier: Option<&str>, answers: Answers) -> Self {
        let (ctx, server, project, _) = left_part_way(name, earlier, Vec::new());
        forgotten(&ctx, &server.setting);
        let _ = record_secret(&ctx, &server.setting, &held(), OPERATION);
        let asked = asking(answers);
        let heard = Arc::new(Heard::default());
        let ctx = ctx.with_http(asked.clone()).with_narrator(heard.clone());
        Self {
            ctx,
            server,
            project,
            asked,
            heard,
        }
    }

    /// The same machine at the next command, its media server answering `answers`.
    fn next(self, answers: Answers) -> Self {
        let asked = asking(answers);
        Self {
            ctx: self.ctx.with_http(asked.clone()),
            asked,
            ..self
        }
    }

    /// How often `operation` was asked.
    fn asked_for(&self, operation: &str) -> usize {
        let path = format!("identity.source/v1/{operation}");
        let requests = self.asked.requests();
        requests
            .iter()
            .filter(|one| one.url.ends_with(&path))
            .count()
    }

    /// Each password the media server was asked to put in force, in turn.
    fn put_in_force(&self) -> Vec<String> {
        media::asked(&self.asked.requests(), "replace_admin_password")
            .iter()
            .filter_map(|body| Some(body.get("replacement")?.as_str()?.to_owned()))
            .collect()
    }

    /// The password the adapter was last handed.
    fn handed(&self) -> Option<String> {
        let upstream = service_config_dir(&self.project, MEDIA_ADAPTER).join(UPSTREAM_FILE);
        let read: BTreeMap<String, String> =
            serde_json::from_slice(&std::fs::read(upstream).ok()?).ok()?;
        read.get(UPSTREAM_PASSWORD).cloned()
    }

    /// Whether that is the password in force.
    fn is_handed(&self) -> bool {
        self.handed().is_some_and(|handed| handed == held())
    }

    /// What the store holds beside the password in force, which is still [`held`].
    fn kept(&self) -> Option<String> {
        let in_force = recorded_secret(&self.ctx, &self.server.setting);
        assert!(in_force.is_some_and(|in_force| in_force == held()));
        replaced_secret(&self.ctx, &self.server.setting)
    }

    /// Whether that is the [`earlier`] password.
    fn keeps_the_earlier(&self) -> bool {
        self.kept().is_some_and(|kept| kept == earlier())
    }

    /// Whether either password is in `said`, in anything narrated or in the record of changes.
    fn is_told(&self, said: &str) -> bool {
        let store = crate::settings::secrets_at(&self.ctx);
        let journal = store.map(|at| at.with_file_name(config::paths::JOURNAL));
        let journal = journal
            .and_then(|at| std::fs::read_to_string(at).ok())
            .unwrap_or_default();
        assert!(!journal.is_empty(), "every recording is journalled");
        let everything = format!("{said}\n{}\n{journal}", self.heard.said().join("\n"));
        everything.contains(&held()) || everything.contains(&earlier())
    }

    /// The doctor's check, asked by somebody, its server reached as any command does.
    async fn check(&self) -> AdministratorCheck {
        AdministratorCheck::new(Some(Administrator {
            id: "jellyfin".to_owned(),
            name: "Jellyfin".to_owned(),
            account: self.server.administrator().unwrap_or_default().to_owned(),
            setting: self.server.setting.clone(),
            on_record: OnRecord::Nothing,
            asked: self.server.identifying(&self.ctx).await,
            ctx: self.ctx.clone(),
            earlier: Some(self.server.clone()),
        }))
    }
}

/// The transport `answers` are scripted over.
fn asking(answers: Answers) -> Arc<Fake> {
    Fake::by_path_in_turn(vec![
        (media::identity("whoever"), answers.signs_in),
        (
            media::identity("replace_admin_password"),
            vec![answers.replaces],
        ),
        (media::identity("standing"), vec![answers.stands]),
        (media::identity("sessions"), vec![answers.signed_in]),
        (media::identity("household"), vec![Answer::reply(200, "[]")]),
    ])
}

/// **The password in force is set again where the server takes the one before it**, which is
/// then seen refused and stays the one before, and the adapter holds the one in force.
#[tokio::test]
async fn the_password_in_force_is_set_again_where_the_server_takes_the_one_before_it() {
    let machine = Machine::answering("returned-set", Answers::default());

    let came = returned(&machine.ctx, &machine.server).await;

    assert_eq!(came, Ok(()));
    assert!(machine.keeps_the_earlier());
    assert!(machine.is_handed());
    assert!(machine.put_in_force().iter().eq([&held()]));
    assert_eq!(machine.asked_for("whoever"), 4);
    assert_eq!(machine.asked_for("standing"), 1);
    assert!(!last_refused(&machine.ctx, &machine.server.setting));
    assert!(!machine.is_told(""));
}

/// **Somebody's own server is tried as the account lemonfiber made there**, so no other
/// account there is locked over passwords that were never its own.
#[tokio::test]
async fn a_connected_server_is_tried_as_the_account_made_there_alone() {
    let answers = Answers {
        signs_in: vec![refuses()],
        ..Answers::default()
    };
    let mut machine = Machine::answering("returned-connected", answers);
    machine.server.served.operated = Some(crate::wiring::Operated {
        server: "4815162342".to_owned(),
        account: Some("lemonfiber-a1b2c3".to_owned()),
    });

    let came = returned(&machine.ctx, &machine.server).await;

    assert!(came.is_err_and(|why| why.contains("takes neither")));
    let asked = media::asked(&machine.asked.requests(), "whoever");
    assert_eq!(asked.len(), 2);
    for body in asked {
        let named = body.get("name").and_then(serde_json::Value::as_str);
        assert_eq!(named, Some("lemonfiber-a1b2c3"));
    }
}

/// **It is not said to be done before both were tried**: a server that goes on taking the
/// earlier password, or does not take the one in force, leaves the earlier one kept.
#[tokio::test]
async fn it_is_done_only_once_the_earlier_one_is_refused_and_the_one_in_force_taken() {
    for (name, signs_in, says) in [
        (
            "returned-both",
            vec![refuses(), signed(), signed()],
            "still takes the earlier password",
        ),
        (
            "returned-unset",
            vec![refuses(), signed(), refuses(), refuses()],
            "does not take the password in force",
        ),
        (
            "returned-unproven",
            vec![refuses(), signed(), unsaid()],
            "did not say which password",
        ),
    ] {
        let machine = Machine::answering(
            name,
            Answers {
                signs_in,
                ..Answers::default()
            },
        );

        let came = returned(&machine.ctx, &machine.server).await;

        let said = came.err().unwrap_or_default();
        assert!(said.contains(says), "{name}: {said}");
        assert!(!machine.is_told(&said), "{name}");
        assert!(machine.keeps_the_earlier(), "{name}");
        assert!(
            last_refused(&machine.ctx, &machine.server.setting),
            "{name}"
        );
    }
}

/// **What is still signed in from before is said**, by its name where the server lists it.
#[tokio::test]
async fn a_sign_in_the_server_did_not_end_is_said() {
    let stands = |said: &str| Answer::reply(200, said);
    for (name, stood, signed_in, says) in [
        (
            "returned-listed",
            stands("false"),
            devices(&["television"]),
            "television (an app)",
        ),
        (
            "returned-standing",
            stands("true"),
            devices(&[]),
            "did not show that it ended",
        ),
        (
            "returned-unlisted",
            stands("false"),
            unsaid(),
            "did not show that it ended",
        ),
    ] {
        let machine = Machine::answering(
            name,
            Answers {
                stands: stood,
                signed_in,
                ..Answers::default()
            },
        );

        let came = returned(&machine.ctx, &machine.server).await;

        let said = came.err().unwrap_or_default();
        assert!(said.contains(says), "{name}: {said}");
        assert!(said.contains("refuses the one before it"), "{name}: {said}");
        assert!(machine.keeps_the_earlier(), "{name}");
    }
}

/// **Cut off before the server was given the one in force**, the next look finds the one in
/// force refused though the adapter still signs in with the earlier one, and does it again.
#[tokio::test]
async fn a_run_cut_off_before_the_server_was_given_it_is_done_again() {
    let machine = Machine::answering("returned-cut-before", Answers::default());
    refused_now(&machine.ctx, &machine.server.setting);
    assert_eq!(
        machine.server.hand_upstream(&machine.ctx, &earlier()),
        Ok(())
    );

    let found = machine.check().await.run().await;

    assert!(
        matches!(found.as_slice(), [one] if matches!(one.verdict, Verdict::Fail(_))),
        "{found:?}"
    );
    let machine = machine.next(Answers::default());
    assert_eq!(returned(&machine.ctx, &machine.server).await, Ok(()));
    assert!(machine.keeps_the_earlier());
    assert!(machine.is_handed());
}

/// Whether the next look at a run cut off once the server was given the password in force,
/// its adapter then holding `holds`, finishes it without setting the password again.
async fn finished_by_the_next(name: &str, holds: &str) -> bool {
    let machine = Machine::answering(
        name,
        Answers {
            signs_in: vec![signed(), refuses(), signed()],
            ..Answers::default()
        },
    );
    refused_now(&machine.ctx, &machine.server.setting);
    assert_eq!(machine.server.hand_upstream(&machine.ctx, holds), Ok(()));

    let came = returned(&machine.ctx, &machine.server).await;

    assert_eq!(came, Ok(()), "{name}");
    assert!(machine.keeps_the_earlier(), "{name}");
    assert!(machine.is_handed(), "{name}");
    machine.put_in_force().is_empty() && !last_refused(&machine.ctx, &machine.server.setting)
}

/// **Cut off once the server was given the one in force**, its adapter still holding the
/// earlier one: the next hands the adapter the one in force and finishes it.
#[tokio::test]
async fn a_run_cut_off_before_the_adapter_was_handed_it_hands_it_over() {
    assert!(finished_by_the_next("returned-cut-unhanded", &earlier()).await);
}

/// **Cut off once the adapter was handed the one in force**, before anything was proven: the
/// next proves it.
#[tokio::test]
async fn a_run_cut_off_once_the_adapter_was_handed_it_is_proven_by_the_next() {
    assert!(finished_by_the_next("returned-cut-handed", &held()).await);
}

/// **A server that fails as it is given the one in force**, whichever it then takes: what
/// stopped is said, nothing recorded changes, and the next one finishes it.
#[tokio::test]
async fn a_server_that_fails_as_it_is_given_it_is_finished_by_the_next() {
    for (name, next, sets) in [
        ("returned-cut-taken", vec![signed(), refuses(), signed()], 0),
        (
            "returned-cut-untaken",
            vec![refuses(), signed(), refuses(), signed()],
            1,
        ),
    ] {
        let leaking = Refusal::new(
            Kind::Refused,
            format!("{} to {} was cut off", earlier(), held()),
        );
        let leaking = Answer::served(
            Kind::Refused.status(),
            PROBLEM,
            serde_json::to_string(&leaking).unwrap_or_default(),
        );
        let machine = Machine::answering(
            name,
            Answers {
                replaces: leaking,
                ..Answers::default()
            },
        );
        let came = returned(&machine.ctx, &machine.server).await;
        let said = came.err().unwrap_or_default();
        assert!(said.contains("running this again"), "{name}");
        assert!(!machine.is_told(&said), "{name}");
        assert!(machine.keeps_the_earlier(), "{name}");
        assert!(machine.is_handed(), "{name}");

        let machine = machine.next(Answers {
            signs_in: next,
            ..Answers::default()
        });

        assert_eq!(returned(&machine.ctx, &machine.server).await, Ok(()));
        assert_eq!(machine.asked_for("replace_admin_password"), sets, "{name}");
        assert!(machine.keeps_the_earlier(), "{name}");
        assert!(machine.is_handed(), "{name}");
    }
}

/// **A server that locked the account is waited out and asked once more**, so the right
/// password is not taken for a wrong one.
#[tokio::test(start_paused = true)]
async fn a_server_that_does_not_say_is_asked_once_more_after_a_while() {
    let machine = Machine::answering(
        "returned-locked",
        Answers {
            signs_in: vec![unsaid(), refuses(), signed(), refuses(), signed()],
            ..Answers::default()
        },
    );
    let began = tokio::time::Instant::now();

    assert_eq!(returned(&machine.ctx, &machine.server).await, Ok(()));

    assert!(began.elapsed() >= std::time::Duration::from_secs(60));
    assert!(machine.keeps_the_earlier());
    assert!(!machine.is_told(""));
}

/// A server that takes neither, or goes on not saying, is left as it is, and so is what is
/// recorded.
#[tokio::test(start_paused = true)]
async fn a_server_that_takes_neither_or_does_not_say_is_left_as_it_is() {
    for (name, signs_in, asks, said) in [
        ("returned-neither", vec![refuses()], 2, "takes neither"),
        ("returned-unsaid", vec![unsaid()], 2, "did not say"),
        (
            "returned-earlier-unsaid",
            vec![refuses(), unsaid()],
            3,
            "did not say",
        ),
    ] {
        let machine = Machine::answering(
            name,
            Answers {
                signs_in,
                ..Answers::default()
            },
        );

        let came = returned(&machine.ctx, &machine.server).await;

        assert!(
            came.as_ref()
                .is_err_and(|why| why.contains(said) && why.contains("nothing was changed")),
            "{name}: {came:?}"
        );
        assert_eq!(machine.asked_for("whoever"), asks, "{name}");
        assert_eq!(machine.asked_for("replace_admin_password"), 0, "{name}");
        assert!(machine.keeps_the_earlier(), "{name}");
        assert_eq!(machine.handed(), None, "{name}");
    }
}

/// A server whose adapter cannot be asked, and one lemonfiber holds no password for, are left
/// as they are, and nothing signs in there.
#[tokio::test(start_paused = true)]
async fn a_server_that_cannot_be_asked_or_has_no_password_held_is_left_as_it_is() {
    let unasked = Machine::answering("returned-unasked", Answers::default());
    let key = crate::plugin::key_file(&unasked.project, MEDIA_ADAPTER);
    assert!(std::fs::remove_file(key).is_ok());
    let unheld = Machine::answering("returned-unheld", Answers::default());
    let forgot = crate::app::targets::forget_secret(&unheld.ctx, &unheld.server.setting, OPERATION);
    assert!(forgot.is_ok());

    for (machine, said) in [(&unasked, "did not say"), (&unheld, "takes neither")] {
        let came = returned(&machine.ctx, &machine.server).await;

        assert!(
            came.as_ref().is_err_and(|why| why.contains(said)),
            "{came:?}"
        );
        assert_eq!(machine.asked_for("whoever"), 0, "{said}");
        assert_eq!(machine.handed(), None, "{said}");
    }
}

/// A password on record as refused stays unproven where the server does not say whether it
/// takes it.
#[tokio::test]
async fn a_password_on_record_as_refused_is_unproven_where_the_server_does_not_say() {
    let machine = Machine::answering(
        "returned-check-unsaid",
        Answers {
            signs_in: vec![unsaid()],
            ..Answers::default()
        },
    );
    refused_now(&machine.ctx, &machine.server.setting);

    let found = machine.check().await.run().await;

    assert!(
        matches!(found.as_slice(), [one] if matches!(one.verdict, Verdict::Unverified { .. })),
        "{found:?}"
    );
    assert!(last_refused(&machine.ctx, &machine.server.setting));
}

/// **Where no earlier password is kept, the one held is asked about alone**: taken, the
/// adapter is handed it, and refused, nothing is changed.
#[tokio::test]
async fn without_an_earlier_password_the_one_held_is_asked_about_alone() {
    for (name, signs_in, asks) in [
        ("returned-alone", vec![signed()], 2),
        ("returned-alone-refused", vec![refuses()], 1),
    ] {
        let machine = Machine::holding(
            name,
            None,
            Answers {
                signs_in,
                ..Answers::default()
            },
        );

        let came = returned(&machine.ctx, &machine.server).await;

        let is_taken = asks == 2;
        assert_eq!(came.is_ok(), is_taken, "{name}: {came:?}");
        assert_eq!(machine.handed().is_some(), is_taken, "{name}");
        assert_eq!(machine.asked_for("whoever"), asks, "{name}");
        assert_eq!(machine.asked_for("replace_admin_password"), 0, "{name}");
        assert_eq!(machine.kept(), None, "{name}");
    }
}

/// **The same older data brought back a second time is set right again** after the doctor's
/// repair, since the password before the one in force is still kept.
#[tokio::test]
async fn older_data_brought_back_again_is_set_right_again() {
    let mut machine = Machine::answering("returned-again", Answers::default());

    for time in 1..=2 {
        assert_eq!(
            returned(&machine.ctx, &machine.server).await,
            Ok(()),
            "{time}"
        );
        assert!(machine.keeps_the_earlier(), "{time}");
        assert!(machine.is_handed(), "{time}");
        assert_eq!(machine.asked_for("replace_admin_password"), 1, "{time}");
        machine = machine.next(Answers::default());
    }
}

/// **The doctor offers that where the server refuses the password held, saying who is signed
/// out, and carries it out**, and offers nothing where nothing was found wrong.
#[tokio::test]
async fn the_doctor_offers_to_set_the_password_held_again_and_does() {
    let machine = Machine::answering("returned-repaired", Answers::default());
    refused_now(&machine.ctx, &machine.server.setting);

    let check = machine.check().await;
    let found = check.run().await;

    let said = format!("{found:?}");
    assert!(said.contains("lemonfiber doctor --fix"), "{said}");
    assert!(
        matches!(found.as_slice(), [one] if matches!(&one.verdict, Verdict::Fail(raised)
            if raised.state.mendable())),
        "{said}"
    );
    let Some(mender) = check.mender() else {
        unreachable!("the check mends");
    };
    assert!(mender.repairs(&[]).is_empty());
    let offered = mender.repairs(&found);
    let [repair] = offered.as_slice() else {
        unreachable!("one repair is offered: {offered:?}");
    };
    assert_eq!(repair.check, "credentials.jellyfin");
    assert!(
        matches!(repair.effects.as_slice(), [one] if one.contains("signed out")),
        "{repair:?}"
    );
    assert_eq!(
        mender.writes_to(repair),
        vec![machine.server.setting.clone()]
    );
    let machine = machine.next(Answers::default());
    let check = machine.check().await;
    let Some(mender) = check.mender() else {
        unreachable!("the check mends");
    };
    assert_eq!(mender.mend(repair).await, Attempt::carried());
    assert!(machine.keeps_the_earlier());
    let passes = check.run().await;
    assert!(
        matches!(passes.as_slice(), [one] if matches!(one.verdict, Verdict::Pass { .. })),
        "{passes:?}"
    );
}
