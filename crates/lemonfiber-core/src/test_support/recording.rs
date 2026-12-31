//! The environment files and stores a test stands on, written where lemonfiber writes
//! them.

/// The same file with nothing recorded in it, for a test about anything but the
/// password.
///
/// Built rather than written at the call site: an empty string literal beside a password
/// key reads to a secret scanner as a hard-coded credential, and a fixture that has to
/// be argued about every time it is scanned is worse than one that says what it means.
#[track_caller]
pub(crate) fn env_without_password(name: &str) -> lemonfiber_fixtures::scratch::Scratch {
    recorded(name, None)
}

/// A private env file recording the stack's torrent client's password, at a scratch path
/// unique to the test so concurrent tests do not share one.
///
/// It names `config::store`, which is why it is on this side of the fixtures boundary.
#[track_caller]
pub(crate) fn env_at(name: &str, password: &str) -> lemonfiber_fixtures::scratch::Scratch {
    recorded(name, Some(password))
}

/// The file itself, with a password where there is one.
///
/// The absence is `None` rather than an empty string, so a test that wants no password
/// says so instead of writing a blank one — which reads to a secret scanner as a
/// hard-coded credential and to a reader as a password that happens to be empty.
#[track_caller]
fn recorded(name: &str, password: Option<&str>) -> lemonfiber_fixtures::scratch::Scratch {
    let path = lemonfiber_fixtures::scratch::Scratch::unmade(&format!("env-{name}")).within(".env");
    assert!(
        crate::config::store::write(&path, "").is_ok(),
        "the scratch env file is written"
    );
    if let Some(password) = password.filter(|password| !password.is_empty()) {
        held_secret(&path, "DOWNLOAD_TORRENT_PASSWORD", password);
    }
    path
}

/// `ctx`, with what its environment files hold filed into the stores, as every run files
/// them before anything of it reads them.
pub(crate) fn filed(ctx: crate::app::Ctx) -> crate::app::Ctx {
    crate::settings::filing::filed(&ctx);
    let _ = crate::settings::filing::stack(&ctx);
    let _ = crate::settings::filing::credentials(&ctx);
    ctx
}

/// `value` recorded under `key` where lemonfiber records it: in the secret store beside
/// the environment file `env` where `key` names a credential, and in the file otherwise.
#[track_caller]
pub(crate) fn recorded_as(env: &std::path::Path, key: &str, value: &str) {
    if crate::settings::legacy::held_as(key).is_some() {
        held_secret(env, key, value);
    } else {
        assert!(
            crate::config::store::set(env, key, value).is_ok(),
            "the scratch environment file records {key}"
        );
    }
}

/// `value` held in the secret store beside the environment file `env`, under the name the
/// store holds the credential `key` as, the way lemonfiber records one.
#[track_caller]
pub(crate) fn held_secret(env: &std::path::Path, key: &str, value: &str) {
    let name = crate::settings::legacy::held_as(key);
    assert!(name.is_some(), "{key} is a credential the store holds");
    let name = name.unwrap_or_default();
    let keeping = [crate::settings::Keeping {
        name: &name,
        value,
        from: crate::settings::Source::Minted,
        at: 1,
    }];
    assert!(
        crate::settings::kept(
            &env.with_file_name(crate::config::paths::SECRETS),
            &keeping,
            &lemonfiber_fixtures::ports::Chance::cycling(),
            &|_| Ok(()),
        )
        .is_ok(),
        "the scratch secret store holds {name}"
    );
}

/// The secret `secret` of `plugin` held in `ctx`'s secret store as the operator gives one.
#[track_caller]
pub(crate) fn given_secret(ctx: &crate::app::Ctx, plugin: &str, secret: &str) {
    let name = crate::settings::named(plugin, secret);
    let keeping = [crate::settings::Keeping {
        name: &name,
        value: "given",
        from: crate::settings::Source::Operator,
        at: 1,
    }];
    assert!(
        crate::settings::kept(
            &crate::settings::secrets_at(ctx).unwrap_or_default(),
            &keeping,
            &lemonfiber_fixtures::ports::Chance::cycling(),
            &|_| Ok(()),
        )
        .is_ok(),
        "the scratch secret store holds what the operator gave"
    );
}

/// `ctx` with each of `recorded` recorded as the operator's setting; nothing where `ctx`
/// names no env file.
pub(crate) fn settings_recorded(ctx: &crate::app::Ctx, recorded: &[(&str, &str)]) {
    let pairs: std::collections::BTreeMap<&str, Option<&str>> = recorded
        .iter()
        .map(|(name, value)| (*name, Some(*value)))
        .collect();
    let _ = ctx.settings.env_file.as_deref().map(|env| {
        crate::settings::store::recorded(
            &env.with_file_name(crate::config::paths::SETTINGS),
            &pairs,
        )
    });
}

/// What `job` keeps of its wakes: whether it ever completed one, and why its last came to
/// nothing where it did.
pub(crate) fn woke(ctx: &crate::app::Ctx, job: &str) -> (bool, Option<String>) {
    let kept: serde_json::Value = crate::app::targets::beside_env(ctx, crate::config::paths::WAKES)
        .and_then(|directory| std::fs::read(directory.join(format!("{job}.json"))).ok())
        .and_then(|text| serde_json::from_slice(&text).ok())
        .unwrap_or_default();
    let why = kept
        .pointer("/missed/why")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned);
    (kept.get("completed").is_some(), why)
}

/// `plugin`, installed on `ctx`, recorded instead at the newest copy an earlier release
/// shipped of it, then as `change` makes it.
#[track_caller]
pub(crate) fn aged(
    ctx: &crate::app::Ctx,
    plugin: &str,
    change: impl Fn(&mut crate::plugin::Installed),
) {
    let earlier = lemonfiber_bundled::EARLIER
        .iter()
        .rfind(|one| one.first_party.plugin == plugin && one.withdrawn.is_none());
    let mut register = crate::app::plugins::read_or_empty(ctx);
    let installed = register
        .installed()
        .iter()
        .find(|one| one.plugin == plugin)
        .cloned();
    let recorded = earlier.zip(installed).map(|(earlier, mut was)| {
        earlier.first_party.manifest.clone_into(&mut was.manifest);
        earlier.first_party.tree.clone_into(&mut was.tree);
        earlier.release.clone_into(&mut was.version);
        change(&mut was);
        register.forget(plugin);
        let kept = crate::app::plugins::kept_at(ctx);
        register.record(was).is_ok() && crate::app::record::keep(kept.as_deref(), &register).is_ok()
    });
    assert_eq!(recorded, Some(true), "{plugin}");
}

/// What a plugin act on `plugin` came to, as a report says it: recorded where `landed`.
pub(crate) fn a_plugin_act(plugin: &str, landed: bool) -> crate::plugin::Installs {
    let would = crate::test_support::an_installed(plugin, Vec::new());
    crate::plugin::Installs {
        demand: None,
        nonconforming: Vec::new(),
        proof: None,
        rehearsed: false,
        agreement: None,
        removal: None,
        installed: Vec::new(),
        install: Some(Box::new(crate::plugin::Install {
            would,
            recorded: landed,
            changes: Vec::new(),
            proofs: Vec::new(),
            against: None,
            verified: None,
            overrides: Vec::new(),
            reversed: None,
            asks: Vec::new(),
            contests: Vec::new(),
            standing_by: Vec::new(),
            recipes_ran: Vec::new(),
            awaits: Vec::new(),
            ended: Vec::new(),
            taking: Vec::new(),
            granting: Vec::new(),
            sharing: Vec::new(),
            restarts: Vec::new(),
            waiting: Vec::new(),
            secured: None,
        })),
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
        unproxied: false,
    }
}

/// `ctx` with every service of its plugins mounting a data location that is not there.
pub(crate) fn drive_gone(ctx: &mut crate::app::Ctx) {
    over_a_drive(ctx);
    let gone = vec![crate::ports::filesystem::Presence::Gone];
    ctx.seams.volume = std::sync::Arc::new(lemonfiber_fixtures::mounted::Drive::settling(gone));
}

/// `ctx` with its data on a drive every installed plugin mounts, there until its engine is told
/// to do `what` and gone from then on; what its engine is told.
pub(crate) fn drive_going(
    ctx: &mut crate::app::Ctx,
    what: &str,
) -> std::sync::Arc<lemonfiber_fixtures::support::Recording> {
    use crate::ports::filesystem::Presence;
    use lemonfiber_fixtures::support::{spoke, Recording};

    over_a_drive(ctx);
    let mounts = std::sync::Arc::new(lemonfiber_fixtures::mounted::Mounts::default());
    let goes = mounts.mounted(DRIVE, Presence::On(9));
    let going = move || drop(goes.mounted(DRIVE, Presence::Gone));
    let runner = std::sync::Arc::new(Recording::answering(Ok(spoke(""))).on(what, going));
    ctx.seams.runner = runner.clone();
    ctx.seams.volume = mounts;
    runner
}

/// Where the drive of [`drive_gone`] and [`drive_going`] is.
const DRIVE: &str = "/Volumes/media";

/// Name [`DRIVE`] as the data location of `ctx`, which every installed plugin mounts.
fn over_a_drive(ctx: &mut crate::app::Ctx) {
    let mut register = crate::plugin::Register::empty();
    for mut one in crate::app::plugins::read_or_empty(ctx).installed().to_vec() {
        for placed in &mut one.services {
            placed.takes_data = true;
        }
        assert!(register.record(one).is_ok());
    }
    let kept = crate::app::plugins::kept_at(ctx);
    let _ = crate::app::record::keep(kept.as_deref(), &register);
    ctx.settings.data_root = Some(std::path::PathBuf::from(DRIVE));
}

/// Whether `state` is a connection left as it is because the data location is not there.
pub(crate) fn left_for_the_drive(state: &crate::seed::State) -> bool {
    matches!(state, crate::seed::State::Skipped { reason }
        if reason.starts_with("nothing was changed") && reason.contains("/Volumes/media"))
}

/// `forms` last started on the machine of `ctx` by somebody, each up whole, on a machine
/// where every part the bundle installs has run.
pub(crate) fn started_whole(ctx: &crate::app::Ctx, forms: &[&str]) {
    super::every_part_has_run(ctx);
    let named: Vec<String> = forms.iter().map(|form| (*form).to_owned()).collect();
    let mut returning = crate::autostart::run::load(ctx);
    returning.started(&named);
    returning.stood();
    crate::autostart::run::save(ctx, &returning);
}
