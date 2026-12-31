//! Each deferred check declares the family and budget of the check it builds.

use super::{
    astray, guarded_keys, owned, plex_link, providing, seasons, stored, tunnel, wired, Stack,
};
use crate::doctor::deferred::Deferred;
use crate::doctor::Check;
use crate::test_support::a_context;

/// Whether `deferred`, once run, built a check of the family and budget it declared
/// before it was built.
async fn declared_what_it_built(deferred: &Deferred) -> bool {
    let _findings = deferred.run().await;
    deferred.built().is_some_and(|built| {
        built.category() == deferred.category() && built.budget() == deferred.budget()
    })
}

/// Narrowing reads the family, and the run is held to the budget, before the check
/// exists — so each has to be the one the built check reports, or a check would be
/// narrowed out of its own family or cut short of its own budget.
#[tokio::test]
async fn each_declares_the_family_and_budget_of_the_check_it_builds() {
    let ctx = a_context().build();
    // Collected rather than matched: the stack this repo embeds always parses, so a
    // fallback would be a branch no passing test can reach.
    let stacks: Vec<Stack> = ctx
        .stack
        .checked_manifest(ctx.today())
        .into_iter()
        .map(|manifest| Stack {
            manifest,
            installed: Vec::new(),
        })
        .collect();
    for stack in &stacks {
        let manifest = &stack.manifest;
        for deferred in [
            stored(&ctx, manifest, None),
            tunnel(&ctx, manifest, None, false),
            tunnel(&ctx, manifest, None, true),
            providing(&ctx, manifest, None),
            wired(&ctx, stack, None),
            seasons(&ctx, manifest),
            astray(&ctx, manifest),
            owned(&ctx, manifest),
            plex_link(&ctx, manifest),
        ] {
            assert!(
                declared_what_it_built(&deferred).await,
                "{:?} declared otherwise",
                deferred.category()
            );
        }
    }
    assert_eq!(stacks.len(), 1, "the embedded stack parses");
}

/// What the claimed check finds of the installed part `claimed-part`, whose adapter answers
/// `owner` to who holds it, its plugin's record changed by `change`; with the stack directory
/// it runs beneath.
async fn claimed_findings(
    name: &str,
    owner: &str,
    change: impl FnOnce(&mut crate::plugin::Installed),
) -> (Vec<crate::doctor::Finding>, std::path::PathBuf) {
    let project = lemonfiber_fixtures::scratch::Scratch::new(name);
    let mut ctx = crate::test_support::contracted_context(&project, "claimed-part", false)
        .build()
        .with_http(lemonfiber_fixtures::http::Fake::by_path(vec![(
            "/lemonfiber/owner.claim/v1/owner",
            lemonfiber_fixtures::http::Answer::reply(200, format!("\"{owner}\"")),
        )]));
    let env = crate::test_support::env_without_password(name);
    ctx.settings.env_file = Some(env.to_path_buf());
    let stack = crate::app::project::directory(&ctx).unwrap_or_default();
    let key = crate::plugin::key_file(&stack, "claimed-part");
    assert!(std::fs::create_dir_all(key.parent().unwrap_or(&key)).is_ok());
    assert!(std::fs::write(&key, crate::test_support::CONTRACTED_KEY).is_ok());
    let mut installed = crate::test_support::contracted(
        "claimer",
        "claimed-part",
        lemonfiber_contract::capabilities::owner::claim::CAPABILITY,
    );
    change(&mut installed);
    let mut register = crate::plugin::Register::empty();
    assert!(register.record(installed).is_ok());
    assert!(
        crate::app::record::keep(crate::app::plugins::kept_at(&ctx).as_deref(), &register).is_ok()
    );
    let manifests: Vec<_> = ctx
        .stack
        .checked_manifest(ctx.today())
        .into_iter()
        .collect();
    let mut findings = Vec::new();
    for manifest in &manifests {
        findings.extend(owned(&ctx, manifest).run().await);
    }
    (findings, stack)
}

/// Every installed service speaking `owner.claim` is a part the claimed check asks after
/// over its contract.
#[tokio::test]
async fn the_claimed_check_asks_every_installed_part_claimed_first_over_its_contract() {
    let (findings, _) = claimed_findings("deferring-owned", "ours", |_| ()).await;
    assert!(
        findings
            .iter()
            .any(|finding| finding.check == "config.claimed.claimed-part"
                && matches!(finding.verdict, crate::doctor::Verdict::Pass { .. })),
        "{findings:?}"
    );
}

/// A part somebody else holds is reported with the directory on this machine its plugin
/// keeps its accounts in.
#[tokio::test]
async fn the_claimed_check_names_the_directory_a_held_parts_accounts_are_kept_in() {
    let (findings, stack) = claimed_findings("deferring-owned-kept", "theirs", |installed| {
        for placed in &mut installed.services {
            placed.fields.accounts_in = vec!["claimed-db".to_owned()];
        }
        installed
            .services
            .push(crate::test_support::a_placed("claimed-db", &[], None));
    })
    .await;
    let kept = crate::plugin::mount_tree(&stack, "claimed-db")
        .display()
        .to_string();
    assert!(
        findings.iter().any(|finding| matches!(&finding.verdict,
            crate::doctor::Verdict::Warn(problem) if problem
                .remedies
                .iter()
                .any(|remedy| remedy.detail.as_deref() == Some(kept.as_str())))),
        "{findings:?}"
    );
}

/// The plex link check's findings over the stack this build carries beside Plex, with
/// `mode` recorded as the link mode where it names one, the media server answering over
/// `http` where it is `running`.
async fn plex_findings(
    name: &str,
    mode: Option<&str>,
    running: bool,
    http: std::sync::Arc<lemonfiber_fixtures::http::Fake>,
) -> Vec<crate::doctor::Finding> {
    use crate::test_support::media;
    let env = crate::test_support::env_without_password(name);
    if let Some(mode) = mode {
        assert!(crate::settings::store::recorded(
            &env.with_file_name(crate::config::paths::SETTINGS),
            &[(crate::plex_link::SETTING, Some(mode))].into(),
        )
        .is_ok());
    }
    let ctx = a_context()
        .settings(crate::config::Settings {
            env_file: Some(env.to_path_buf()),
            ..crate::config::Settings::default()
        })
        .holding(env)
        .build()
        .with_http(http);
    let mut register = crate::plugin::Register::empty();
    let installed = crate::test_support::plexing::plexed()
        .into_iter()
        .chain(
            crate::test_support::guards::GATE
                .installed()
                .map(crate::test_support::plexing::asking_in_plex_too),
        )
        .chain(crate::test_support::requests::REQUESTS.installed());
    for one in installed {
        assert!(register.record(one).is_ok());
    }
    assert!(
        crate::app::record::keep(crate::app::plugins::kept_at(&ctx).as_deref(), &register).is_ok()
    );
    let ctx = if running { media::asking(ctx) } else { ctx };
    let manifests: Vec<_> = ctx
        .stack
        .checked_manifest(ctx.today())
        .into_iter()
        .collect();
    let mut findings = Vec::new();
    for manifest in &manifests {
        findings.extend(plex_link(&ctx, manifest).run().await);
    }
    findings
}

/// The verdict the plex link check gives among `findings`.
fn plex_verdict(findings: &[crate::doctor::Finding]) -> Option<&crate::doctor::Verdict> {
    findings
        .iter()
        .find(|finding| finding.check == crate::doctor::plex_link::CHECK)
        .map(|finding| &finding.verdict)
}

/// Where Plex is the media server the gate routes to, the link check names the request
/// service's own Plex account as the media server answers it.
#[tokio::test]
async fn the_plex_link_check_names_the_request_services_own_account() {
    use crate::test_support::media;
    let account = crate::ports::service::OutsideAccount {
        id: "1001".to_owned(),
        uuid: "a1b2c3".to_owned(),
        username: "lemonfiber-gate".to_owned(),
        title: "lemonfiber-gate".to_owned(),
    };
    let http = lemonfiber_fixtures::http::Fake::by_path(vec![(
        media::serve("account"),
        media::answered(&account),
    )]);

    let findings = plex_findings("deferring-plex", None, true, http).await;

    assert!(
        matches!(plex_verdict(&findings), Some(crate::doctor::Verdict::Pass { note: Some(note) })
            if note.contains("lemonfiber-gate")),
        "{findings:?}"
    );
}

/// In `owner`, the check names the account that claimed Plex where Plex answers, and the
/// operator's own account alone where it cannot be asked.
#[tokio::test]
async fn the_plex_link_check_names_the_claiming_account_where_plex_answers() {
    use crate::test_support::media;
    let claimed = || {
        lemonfiber_fixtures::http::Fake::by_path(vec![(
            crate::test_support::adapted::claiming("claimed_by"),
            media::answered(&Some("4815162342")),
        )])
    };

    let answered = plex_findings("deferring-plex-owner", Some("owner"), true, claimed()).await;
    let unasked = plex_findings("deferring-plex-unasked", Some("owner"), false, claimed()).await;
    let unnamed = plex_findings("deferring-plex-unnamed", Some("shared"), true, claimed()).await;

    let warned = |findings: &[crate::doctor::Finding], id: bool| {
        matches!(plex_verdict(findings), Some(crate::doctor::Verdict::Warn(problem))
            if problem.summary.contains("4815162342") == id)
    };
    assert!(warned(&answered, true), "{answered:?}");
    assert!(warned(&unasked, false), "{unasked:?}");
    assert!(
        matches!(
            plex_verdict(&unnamed),
            Some(crate::doctor::Verdict::Unverified { .. })
        ),
        "{unnamed:?}"
    );
}

/// The VPN check, built over a running guard and torrent client with torrents configured
/// and the VPN declined as `declined` says, the guard answering `up` with `up`: what it
/// found, and each address it asked over a contract, in order.
async fn vpn_asked(
    name: &str,
    declined: bool,
    up: bool,
) -> (Vec<crate::doctor::Finding>, Vec<String>) {
    use crate::test_support::{guard, torrent};
    let http = lemonfiber_fixtures::http::Fake::by_path(vec![
        (
            torrent::operation("peer_port"),
            torrent::answered(&Some(51413_u16)),
        ),
        guard::up(up),
        guard::forwarding(Some(51413)),
    ]);
    let env = crate::test_support::env_without_password(name);
    let ctx = a_context()
        .engine(std::sync::Arc::new(
            guard::running().alongside(torrent::running()),
        ))
        .settings(crate::config::Settings {
            env_file: Some(env.to_path_buf()),
            stack_dir: env.parent().map(|config| config.join("data").join("stack")),
            protocols: crate::config::Protocols::both(),
            vpn_declined: declined,
            ..crate::config::Settings::default()
        })
        .holding(env)
        .build()
        .with_http(http.clone());
    let ctx = guard::keyed(torrent::keyed(ctx));
    guard::tunnelled(&ctx);
    let manifests: Vec<_> = ctx
        .stack
        .checked_manifest(ctx.today())
        .into_iter()
        .collect();
    let project =
        crate::app::targets::project_directory(&ctx.stack, ctx.settings.stack_dir.as_deref());
    let mut findings = Vec::new();
    for manifest in &manifests {
        findings.extend(
            tunnel(&ctx, manifest, project.as_deref(), false)
                .run()
                .await,
        );
    }
    let asked = [
        torrent::operation("peer_port"),
        guard::operation("up"),
        guard::operation("forwarded"),
    ];
    let urls = http
        .requests()
        .into_iter()
        .map(|request| request.url)
        .filter(|url| asked.iter().any(|path| url.contains(path)))
        .collect();
    (findings, urls)
}

/// How many times the VPN check asked the client its port or the guard what it
/// forwarded.
async fn ports_asked(name: &str, declined: bool) -> usize {
    use crate::test_support::{guard, torrent};
    let (port, forwarded) = (
        torrent::operation("peer_port"),
        guard::operation("forwarded"),
    );
    vpn_asked(name, declined, true)
        .await
        .1
        .iter()
        .filter(|url| url.contains(port) || url.contains(forwarded))
        .count()
}

#[tokio::test]
async fn the_vpn_check_asks_the_guard_up_before_anything_else() {
    let (_, asked) = vpn_asked("deferring-up-first", false, true).await;
    let up = crate::test_support::guard::operation("up");
    assert!(asked.len() > 1, "{asked:?}");
    assert!(
        asked.first().is_some_and(|url| url.contains(up)),
        "{asked:?}"
    );
}

#[tokio::test]
async fn a_guard_reporting_its_tunnel_down_is_the_whole_check_and_is_asked_nothing_more() {
    let (findings, asked) = vpn_asked("deferring-down", false, false).await;
    let up = crate::test_support::guard::operation("up");
    assert!(asked.iter().all(|url| url.contains(up)), "{asked:?}");
    assert_eq!(findings.len(), 1, "{findings:?}");
    let finding = findings.first();
    assert_eq!(
        finding.map(|one| one.check.as_str()),
        Some(crate::doctor::vpn::TUNNEL_UP)
    );
    assert_eq!(
        finding.and_then(|one| one.service.as_deref()),
        Some("gluetun")
    );
    let problem = finding.and_then(|one| match &one.verdict {
        crate::doctor::Verdict::Fail(problem) => Some(problem),
        _ => None,
    });
    assert_eq!(
        problem.map(|problem| problem.summary.as_str()),
        Some("Gluetun reports its tunnel down")
    );
    assert_eq!(
        problem.map(|problem| problem.code.as_str()),
        Some(crate::error::codes::vpn::TUNNEL_DOWN.as_str())
    );
}

#[tokio::test]
async fn the_vpn_check_asks_no_port_where_torrents_were_chosen_without_a_vpn() {
    assert!(ports_asked("deferring-guarded", false).await > 0);
    assert_eq!(ports_asked("deferring-unguarded", true).await, 0);
}

/// **A page that asks again and again has a refused password asked about once**, and
/// somebody asking for it has the media server asked again.
#[tokio::test]
async fn a_refused_administrators_password_is_asked_about_again_only_where_somebody_asks() {
    use crate::test_support::media;
    use lemonfiber_contract::wire::Kind;
    use lemonfiber_fixtures::http::Fake;

    let project = lemonfiber_fixtures::scratch::Scratch::new("administrator-by-itself");
    let env = project.join(".env");
    let http = Fake::by_path(vec![
        (
            media::identity("household"),
            media::refused(Kind::Unauthorised),
        ),
        (
            media::identity("whoever"),
            lemonfiber_fixtures::http::Answer::reply(200, "null"),
        ),
    ]);
    let mut ctx = crate::test_support::contracted_context(
        &project,
        crate::test_support::MEDIA_ADAPTER,
        false,
    )
    .build()
    .with_http(http.clone());
    ctx.settings.env_file = Some(env.clone());
    let stack = crate::app::targets::project_directory(&ctx.stack, None).unwrap_or_default();
    let key = crate::plugin::key_file(&stack, crate::test_support::MEDIA_ADAPTER);
    let _ = std::fs::create_dir_all(key.parent().unwrap_or(&stack));
    assert!(std::fs::write(&key, crate::test_support::CONTRACTED_KEY).is_ok());
    let mut register = crate::plugin::Register::empty();
    assert!(register
        .record(crate::test_support::a_contracted_media_server(Some(
            "upstream"
        )))
        .is_ok());
    let kept = crate::app::targets::beside_env(&ctx, crate::config::paths::PLUGINS);
    assert!(crate::app::record::keep(kept.as_deref(), &register).is_ok());
    crate::test_support::recorded_as(
        &env,
        crate::wiring::FILLS_KEY,
        "identity.source=media-adapter",
    );
    let manifests: Vec<_> = ctx
        .stack
        .checked_manifest(ctx.today())
        .into_iter()
        .collect();
    for server in manifests
        .iter()
        .filter_map(|manifest| crate::app::targets::hosted(&ctx, manifest))
    {
        crate::test_support::recorded_as(&env, &server.setting, "held");
    }
    let page = ctx.clone().by_itself();

    for (asking, asked_in_all) in [(&page, 1), (&page, 1), (&ctx, 2), (&page, 2)] {
        for manifest in &manifests {
            let found = super::administrator(asking, manifest).run().await;
            assert!(
                matches!(found.as_slice(), [one]
                    if matches!(one.verdict, crate::doctor::Verdict::Fail(_))),
                "{found:?}"
            );
        }
        assert_eq!(http.requests().len(), asked_in_all, "{:?}", http.requests());
    }
    assert_eq!(manifests.len(), 1, "the embedded stack parses");

    for server in manifests
        .iter()
        .filter_map(|manifest| crate::app::targets::hosted(&ctx, manifest))
    {
        let waiting = crate::app::credentials::pending::pending(&server.setting);
        crate::test_support::recorded_as(&env, &waiting, "waiting");
        crate::app::targets::refused_now(&ctx, &waiting);
    }
    for manifest in &manifests {
        let found = super::administrator(&ctx, manifest).run().await;
        assert!(
            matches!(found.as_slice(), [one]
                if matches!(one.verdict, crate::doctor::Verdict::Fail(_))),
            "{found:?}"
        );
        assert_eq!(http.requests().len(), 2, "neither is asked about again");
    }
}

/// What the check of the keys a stream guard keeps out finds, the guard speaking its
/// contract at `minor`, chosen over the stack's own where `chosen`, holding its own key where
/// `keyed`, refusing `refused`, and the media server listing `one` under each name lemonfiber
/// files a key at.
async fn guarded_findings(
    name: &str,
    minor: u32,
    (chosen, keyed): (bool, bool),
    refused: &[&str],
) -> Vec<crate::doctor::Finding> {
    let choice = chosen.then(|| format!("stream.guard={}", crate::test_support::STREAM_GUARD));
    let filed = vec![crate::test_support::media::answered(&["one"])];
    findings_over(name, minor, (choice, keyed), refused, (Vec::new(), filed)).await
}

/// [`guarded_findings`] with `choice` made, `others` installed as well, each keyed, and the
/// media servers listing keys as `filed` in turn.
async fn findings_over(
    name: &str,
    minor: u32,
    chosen: (Option<String>, bool),
    refused: &[&str],
    beside: (
        Vec<crate::plugin::Installed>,
        Vec<lemonfiber_fixtures::http::Answer>,
    ),
) -> Vec<crate::doctor::Finding> {
    findings_with(name, minor, chosen, refused, beside, (&|_| (), Vec::new())).await
}

/// What a test does to the machine before the check runs.
type Changing = dyn Fn(&mut crate::app::Ctx);

/// [`findings_over`] with `changing` done to the machine first and the guard answering `tries`.
async fn findings_with(
    name: &str,
    minor: u32,
    (choice, keyed): (Option<String>, bool),
    refused: &[&str],
    (others, filed): (
        Vec<crate::plugin::Installed>,
        Vec<lemonfiber_fixtures::http::Answer>,
    ),
    (changing, tries): (&Changing, Vec<crate::ports::service::Tried>),
) -> Vec<crate::doctor::Finding> {
    use crate::test_support::{media, STREAM_GUARD};
    use lemonfiber_contract::capabilities::stream::guard;
    let asked = |operation| {
        let path = lemonfiber_contract::path(guard::CAPABILITY, guard::MAJOR, operation);
        &*Box::leak(path.into_boxed_str())
    };
    let enforced = crate::ports::service::Guarded {
        kept_out: refused
            .iter()
            .map(|key| crate::ports::digest::sha256(key))
            .collect(),
        ..lemonfiber_fixtures::upstream::stream::guarded()
    };
    let project = lemonfiber_fixtures::scratch::Scratch::new(name);
    let mut ctx = crate::test_support::contracted_context(&project, STREAM_GUARD, false)
        .build()
        .with_http(lemonfiber_fixtures::http::Fake::by_path_in_turn(vec![
            (media::serve("filed_as"), filed),
            (asked("guarding"), vec![media::answered(&Some(enforced))]),
            (asked("tried"), vec![media::answered(&tries)]),
        ]));
    let beside: Vec<String> = others
        .iter()
        .flat_map(|one| &one.services)
        .filter(|placed| !placed.speaks.is_empty())
        .map(|placed| placed.service.clone())
        .collect();
    let running: Vec<&str> = std::iter::once(STREAM_GUARD)
        .chain(beside.iter().map(String::as_str))
        .collect();
    ctx.seams.engine = std::sync::Arc::new(
        crate::test_support::contracted_engine(&running).alongside(media::running()),
    );
    let env = crate::test_support::env_without_password(name);
    ctx.settings.env_file = Some(env.to_path_buf());
    changing(&mut ctx);
    if let Some(choice) = choice {
        assert!(crate::config::store::set(&env, crate::wiring::FILLS_KEY, &choice).is_ok());
    }
    let stack = crate::app::project::directory(&ctx).unwrap_or_default();
    let contracted = running
        .iter()
        .map(|service| (*service, crate::test_support::CONTRACTED_KEY));
    for (service, key) in std::iter::once((media::ADAPTER, media::KEY)).chain(contracted) {
        let at = crate::plugin::key_file(&stack, service);
        assert!(std::fs::create_dir_all(at.parent().unwrap_or(&at)).is_ok());
        if keyed || service != STREAM_GUARD {
            assert!(std::fs::write(&at, key).is_ok());
        }
    }
    let mut register = crate::plugin::Register::empty();
    for one in media::moved()
        .into_iter()
        .chain([crate::test_support::a_stream_guard(minor)])
        .chain(others)
    {
        assert!(register.record(one).is_ok());
    }
    assert!(
        crate::app::record::keep(crate::app::plugins::kept_at(&ctx).as_deref(), &register).is_ok()
    );
    let manifests: Vec<_> = ctx
        .stack
        .checked_manifest(ctx.today())
        .into_iter()
        .collect();
    let mut findings = Vec::new();
    for manifest in &manifests {
        findings.extend(guarded_keys(&ctx, manifest).run().await);
    }
    findings
}

/// An installed guard is asked over its contract what it refuses, against the keys the media
/// server lists; one that keeps no key out is asked nothing, nor is one of two with none
/// chosen.
#[tokio::test]
async fn the_guarded_keys_check_asks_the_installed_guard_and_the_media_server() {
    use crate::doctor::Verdict;
    let refusing = guarded_findings("deferring-guarded-keys", 1, (true, true), &["one"]).await;
    assert!(
        matches!(refusing.as_slice(), [one] if matches!(one.verdict, Verdict::Pass { .. })),
        "{refusing:?}"
    );
    let leaving = guarded_findings("deferring-guarded-left", 1, (true, true), &[]).await;
    assert!(!leaving.is_empty(), "nothing was said of a key left out");
    for (said, plugin) in [
        (leaving, None),
        (
            guarded_findings("deferring-guarded-older", 0, (true, true), &["one"]).await,
            Some("lemonfiber plugin update guarding"),
        ),
    ] {
        assert!(
            said.iter()
                .all(|one| matches!(&one.verdict, Verdict::Warn(problem)
                    if problem.code == crate::error::codes::guard::UNREFUSED
                        && plugin.is_none_or(|word| format!("{problem:?}").contains(word)))),
            "{said:?}"
        );
    }
    let silent = guarded_findings("deferring-guarded-silent", 1, (true, false), &["one"]).await;
    assert!(
        matches!(silent.as_slice(), [one] if matches!(one.verdict, Verdict::Unverified { .. })),
        "{silent:?}"
    );
    let contested = guarded_findings("deferring-guarded-two", 1, (false, true), &["one"]).await;
    assert!(
        matches!(contested.as_slice(), [one] if matches!(&one.verdict,
            Verdict::Unverified { reason, .. } if reason.contains("door and stream-guard")
                && reason.contains("lemonfiber wiring fill"))),
        "{contested:?}"
    );
}

/// Where the household signs in through another server than it watches from, the keys at both
/// are held against what the guard refuses, and a list either does not give is said.
#[tokio::test]
async fn the_guarded_keys_check_asks_the_server_watched_from_and_the_one_signed_in_through() {
    use crate::doctor::Verdict;
    use crate::test_support::media::{answered, unavailable};
    let none = || answered(&Vec::<String>::new());
    let choice = "identity.source=media-adapter,media.serve=jellyfin-adapter,\
                  stream.guard=stream-guard";
    let mut found = Vec::new();
    for (name, second) in [
        ("deferring-between-left", vec![answered(&["two"]), none()]),
        ("deferring-between-unread", vec![unavailable()]),
    ] {
        let filed = [vec![answered(&["one"]), none()], second].concat();
        let others = vec![crate::test_support::a_contracted_media_server(None)];
        let set_up = |ctx: &mut crate::app::Ctx| {
            crate::test_support::recorded_as(
                &ctx.settings.env_file.clone().unwrap_or_default(),
                "PLUGIN_CONTRACTED_MEDIA__UPSTREAM_ADMIN_PASSWORD",
                "held",
            );
        };
        let findings = findings_with(
            name,
            1,
            (Some(choice.to_owned()), true),
            &["one"],
            (others, filed),
            (&set_up, Vec::new()),
        )
        .await;
        found.push(
            findings
                .into_iter()
                .map(|one| one.verdict)
                .collect::<Vec<_>>(),
        );
    }
    assert!(
        matches!(found.as_slice(), [left, unread]
            if matches!(left.as_slice(), [Verdict::Warn(one)]
                if one.code == crate::error::codes::guard::UNREFUSED)
                && matches!(unread.as_slice(), [Verdict::Unverified { .. }])),
        "{found:?}"
    );
}

#[tokio::test]
async fn the_guarded_keys_check_names_another_guard_that_still_enforces() {
    use crate::doctor::Verdict;
    let another = crate::test_support::contracted(
        "another",
        "another-guard",
        lemonfiber_contract::capabilities::stream::guard::CAPABILITY,
    );
    for minor in [0, 1] {
        let findings = findings_over(
            &format!("deferring-guard-beside-{minor}"),
            minor,
            (Some("stream.guard=stream-guard".to_owned()), true),
            &["one"],
            (
                vec![another.clone()],
                vec![crate::test_support::media::answered(&["one"])],
            ),
        )
        .await;
        assert!(
            findings
                .iter()
                .any(|one| matches!(&one.verdict, Verdict::Warn(problem)
                if problem.code == crate::error::codes::guard::BESIDE
                    && format!("{problem:?}").contains("lemonfiber plugin remove another"))),
            "{minor}: {findings:?}"
        );
    }
}

/// The guard declared unmanaged and the media server listing one key: the check names it for
/// its operator to refuse and asks the guard nothing.
#[tokio::test]
async fn the_guarded_keys_check_names_what_an_unmanaged_guard_is_to_refuse() {
    use crate::doctor::Verdict;
    let settings = |ctx: &mut crate::app::Ctx| {
        ctx.settings.unmanaged = vec![(
            crate::test_support::STREAM_GUARD.to_owned(),
            "mine".to_owned(),
        )];
    };
    let filed = vec![crate::test_support::media::answered(&["one"])];
    let found = findings_with(
        "deferring-guard-theirs",
        1,
        (None, true),
        &["one"],
        (Vec::new(), filed),
        (&settings, Vec::new()),
    )
    .await;
    assert!(
        matches!(found.as_slice(), [one] if matches!(&one.verdict,
            Verdict::Unverified { reason, remedy }
                if reason.contains(&crate::ports::digest::sha256("one"))
                    && reason.contains("unmanaged")
                    && remedy.detail.is_none())),
        "{found:?}"
    );
}

/// A key the request gate left at the server signed in through before is told from its own,
/// and one a server listed when it was last read is known while it does not answer.
#[tokio::test]
async fn the_guarded_keys_check_knows_a_former_key_and_one_a_silent_server_listed_before() {
    use crate::doctor::Verdict;
    use crate::test_support::media::{answered, unavailable};
    let choice = "identity.source=media-adapter,media.serve=jellyfin-adapter,\
                  stream.guard=stream-guard";
    let none = || answered(&Vec::<String>::new());
    for (name, first) in [
        ("deferring-former-listed", vec![none(), answered(&["left"])]),
        ("deferring-former-silent", vec![unavailable()]),
    ] {
        let remembering = |ctx: &mut crate::app::Ctx| {
            let made = crate::app::keeping_out::made::changed(ctx, |record| {
                record.made(
                    crate::app_keys::GATE_APP,
                    "jellyfin",
                    &crate::ports::digest::sha256("left"),
                );
            });
            assert!(made.is_ok(), "{made:?}");
        };
        let others = vec![crate::test_support::a_contracted_media_server(None)];
        let tried = crate::ports::service::Tried {
            key: crate::ports::digest::sha256("left"),
            from: "192.168.1.7".to_owned(),
            first: 1,
            last: 1,
            times: 1,
        };
        let found = findings_with(
            name,
            1,
            (Some(choice.to_owned()), true),
            &["left"],
            (others, [first, vec![none(), none()]].concat()),
            (&remembering, vec![tried]),
        )
        .await;
        assert!(
            found
                .iter()
                .any(|one| matches!(&one.verdict, Verdict::Warn(problem)
                if problem.code == crate::error::codes::guard::TRIED
                    && format!("{problem:?}").contains("former key at jellyfin"))),
            "{name}: {found:?}"
        );
    }
}
