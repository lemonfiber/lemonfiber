//! A password minted for the media server's first run, until the server is seen to take it.

use lemonfiber_fixtures::passwords::{a_password, another_password};

use super::*;

/// A media server whose first run waits, answering each attempt to create its
/// administrator in turn, with a household on the way in only once it was created.
fn creating(created: Vec<Answer>) -> Arc<Fake> {
    use crate::test_support::media;
    Fake::by_path_in_turn(vec![
        (
            media::identity("startup_completed"),
            vec![media::answered(&false)],
        ),
        (media::identity("create_admin"), created),
    ])
}

/// Each password the media server was asked to create its administrator with, in turn.
fn asked_with(asked: &Fake) -> Vec<String> {
    crate::test_support::media::asked(&asked.requests(), "create_admin")
        .iter()
        .filter_map(|body| Some(body.get("password")?.as_str()?.to_owned()))
        .collect()
}

/// A machine a first run is tried on more than once, over one stack whose media server's
/// adapter holds [`untouched`].
struct Machine {
    ctx: Ctx,
    http: Arc<Fake>,
    project: lemonfiber_fixtures::scratch::Scratch,
    _env: lemonfiber_fixtures::scratch::Scratch,
}

/// What the adapter's credential file holds until it is handed one.
fn untouched() -> String {
    another_password()
}

/// The setting the administrator's password in force is recorded under.
const SETTING: &str = crate::config::IDENTITY_SOURCE_ADMIN_PASSWORD_KEY;

impl Machine {
    /// One that records `in_force`, whose media server is not seen to take the first
    /// password it is given, and takes the second.
    fn holding(name: &str, in_force: Option<&str>) -> Self {
        use crate::test_support::media;
        let env = config_scratch(&format!("jellyfin-{name}"));
        if let Some(parent) = env.parent() {
            assert!(std::fs::create_dir_all(parent).is_ok());
        }
        if let Some(in_force) = in_force {
            crate::test_support::recorded_as(&env, SETTING, in_force);
        }
        let http = creating(vec![
            media::refused(lemonfiber_contract::wire::Kind::Unavailable),
            media::taken(),
        ]);
        let machine = Self {
            ctx: seed_ctx(true, Some(vec![0x11; 24]), Some(env.to_path_buf()))
                .with_http(http.clone()),
            http,
            project: lemonfiber_fixtures::scratch::Scratch::new(&format!("stack-{name}")),
            _env: env,
        };
        let upstream = machine.upstream();
        let made = upstream.parent().map(std::fs::create_dir_all);
        assert!(made.is_some_and(|made| made.is_ok()));
        assert!(std::fs::write(&upstream, untouched()).is_ok());
        machine
    }

    /// Where the media server's adapter reads the credential it signs in with.
    fn upstream(&self) -> std::path::PathBuf {
        crate::plugin::key_file(&self.project, crate::test_support::media::ADAPTER)
            .with_file_name(lemonfiber_contract::adapter::UPSTREAM_FILE)
    }

    /// Whether the adapter was handed `password`.
    fn is_handed(&self, password: &str) -> bool {
        std::fs::read_to_string(self.upstream()).is_ok_and(|held| held.contains(password))
    }

    /// What the store holds as in force, and what waits to be.
    fn kept(&self) -> (Option<String>, Option<String>) {
        let waiting = crate::app::credentials::pending::pending(SETTING);
        (
            recorded_secret(&self.ctx, SETTING),
            recorded_secret(&self.ctx, &waiting),
        )
    }

    /// Whether a run of the identity's first half wired the media server.
    async fn wires(&self) -> bool {
        let base = crate::baseline::Baseline::new();
        identity_at(&self.ctx, &[media_server_svc()], &[], &base, &self.project)
            .await
            .0
            .iter()
            .any(|one| matches!(one.state, crate::seed::State::Wired))
    }
}

/// **A password not seen taken is never the one in force.** A media server that does not
/// take the one minted for it leaves that one waiting and its adapter as it was. The next
/// run gives the server that same one, and only once it was taken is it in force and in the
/// adapter's hands.
#[tokio::test]
async fn a_password_the_media_server_was_not_seen_to_take_waits_and_is_given_again() {
    let machine = Machine::holding("not-taken", None);

    assert!(!machine.wires().await);

    let (in_force, waiting) = machine.kept();
    assert_eq!(in_force, None);
    let minted = waiting.unwrap_or_default();
    assert!(!minted.is_empty(), "the one minted is kept");
    assert!(machine.is_handed(&untouched()));

    assert!(machine.wires().await, "{:?}", machine.http.requests());

    assert_eq!(machine.kept(), (Some(minted.clone()), None));
    assert_eq!(
        asked_with(&machine.http),
        vec![minted.clone(), minted.clone()]
    );
    assert!(machine.is_handed(&minted));
}

/// **A password in force is given again where the first run is not done**, and none is
/// minted over it: a media server that took it and was cut off before its last step refuses
/// any other.
#[tokio::test]
async fn a_password_in_force_is_given_again_where_the_first_run_is_not_done() {
    let held = a_password();
    let machine = Machine::holding("in-force", Some(&held));
    let keeps_it_alone =
        |machine: &Machine| matches!(machine.kept(), (Some(kept), None) if kept == held);

    machine.wires().await;

    assert!(keeps_it_alone(&machine));
    assert!(machine.is_handed(&untouched()));

    machine.wires().await;

    assert!(keeps_it_alone(&machine));
    assert!(asked_with(&machine.http).iter().eq([&held, &held]));
    assert!(machine.is_handed(&held));
}

/// **A first run that was cut off is finished with the password it kept**, whether the media
/// server has finished its setup by itself since or still waits for the last step: the one
/// kept goes in force, and none is minted.
#[tokio::test]
async fn a_first_run_that_was_cut_off_is_finished_with_the_password_it_kept() {
    use crate::app::credentials::pending::pending;
    use crate::test_support::media;
    let setting = crate::config::IDENTITY_SOURCE_ADMIN_PASSWORD_KEY;
    for completed in [true, false] {
        let env = config_scratch(&format!("jellyfin-cut-off-{completed}"));
        if let Some(parent) = env.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        crate::test_support::recorded_as(&env, &pending(setting), &a_password());
        let signed = Answer::reply(200, r#"{"id":"admin","token":"granted"}"#);
        let http = Fake::by_path_in_turn(vec![
            (media::identity("whoever"), vec![signed]),
            (
                media::identity("startup_completed"),
                vec![media::answered(&completed)],
            ),
            (media::identity("create_admin"), vec![media::taken()]),
        ]);
        let ctx = seed_ctx(true, None, Some(env.to_path_buf())).with_http(http.clone());

        let server = [media_server_svc()];
        let records = crate::baseline::Baseline::new();
        let (wirings, _, _) = identity_in(&ctx, &server, &[], &records).await;

        assert!(
            matches!(wirings.as_slice(), [one] if matches!(
                one.state,
                crate::seed::State::Wired | crate::seed::State::AlreadyWired
            )),
            "{wirings:?}"
        );
        let recorded = |key: &str| crate::app::targets::recorded_secret(&ctx, key);
        assert!(recorded(setting).is_some_and(|kept| kept == a_password()));
        assert_eq!(recorded(&pending(setting)), None);
        let given: Vec<String> = http
            .requests()
            .into_iter()
            .filter(|one| one.url.ends_with("create_admin"))
            .filter_map(|one| one.body)
            .collect();
        assert_eq!(given.len(), usize::from(!completed));
        assert!(given.iter().all(|body| body.contains(&a_password())));
        let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
    }
}
