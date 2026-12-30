use std::path::{Path, PathBuf};
use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::ports::{Chance, Renamed, STAMPED};
use lemonfiber_fixtures::stack::LIBRARY;
use serde_json::{json, Value};

use super::{known, Known, ANSWERS_WITHIN};
use crate::app::Ctx;
use crate::bundle::run::{collect, Wanted};
use crate::bundle::{Contents, Filenames};
use crate::collected::store::{Asking, Standing};
use crate::collected::Unit;
use crate::config::paths::Paths;
use crate::device_keys::Backing;
use crate::household::run::as_owner;
use crate::keys::{Minter, Purpose, Scope, Secret};
use crate::model::{BackendKind, BackendProof, ChosenBy, CleanupRule};
use crate::notify::backends::Backend;
use crate::ports::docker::{Health, Lifecycle};
use crate::ports::media::Kind;
use crate::ports::service::{Medium, MusicUnit};
use crate::stored::every;
use crate::test_support::{a_context, media, moved_household, nowhere, Reporting};

/// A record of the layout a household's names are read from, what writes one holding names,
/// and each name it then holds with what it is replaced by.
struct Source {
    accessor: &'static str,
    written: fn(&Paths),
    holds: &'static [(&'static str, &'static str)],
    at: fn(&Paths) -> PathBuf,
}

/// Every record names are read from.
const SOURCES: [Source; 11] = [
    Source {
        accessor: "asks",
        written: asked,
        holds: &[("Hounds of Love", "title"), ("Kate Bush", "title")],
        at: Paths::asks,
    },
    Source {
        accessor: "asked_as_owner",
        written: filed_as_owner,
        holds: &[
            ("Bodil", "member"),
            ("Cosimo", "member"),
            ("Dagny", "member"),
            ("Solaris", "title"),
            ("Stalker", "title"),
        ],
        at: Paths::asked_as_owner,
    },
    Source {
        accessor: "device_keys",
        written: let_in,
        holds: &[("Bodils tablet", "device")],
        at: Paths::device_keys,
    },
    Source {
        accessor: "push_endpoints",
        written: woken,
        holds: &[("Cosimos fiets", "device")],
        at: Paths::push_endpoints,
    },
    Source {
        accessor: "keys",
        written: minted,
        holds: &[("keukenscherm", "device"), ("Evander", "member")],
        at: Paths::keys,
    },
    Source {
        accessor: "notify_backends",
        written: delivered,
        holds: &[("huisalarm", "endpoint"), ("Gezinsnieuws", "endpoint")],
        at: Paths::notify_backends,
    },
    Source {
        accessor: "journal",
        written: journalled,
        holds: &[
            ("Nostalghia", "title"),
            ("Fenna", "member"),
            ("zolderlaptop", "device"),
            ("halfaantal", "device"),
            ("weerstation", "device"),
        ],
        at: Paths::journal,
    },
    Source {
        accessor: "playback",
        written: played,
        holds: &[("Severance", "title"), ("Hello Ms Cobel", "title")],
        at: |paths| paths.playback().join("days").join("2026-08-17.json"),
    },
    Source {
        accessor: "cleanup",
        written: planned,
        holds: &[("Andrei Rublev", "title")],
        at: |paths| paths.cleanup().join("plans.json"),
    },
    Source {
        accessor: "healing",
        written: healed,
        holds: &[
            ("Offret", "title"),
            ("Offret.1986.1080p-GRP", "title"),
            ("Zerkalo", "title"),
            ("Zerkalo.1975.720p-GRP", "title"),
        ],
        at: Paths::healing,
    },
    Source {
        accessor: "watcher",
        written: monitored,
        holds: &[
            ("oud.kuil.example", "address"),
            ("tuin.example", "address"),
            ("192.168.9.4", "address"),
        ],
        at: Paths::watcher,
    },
];

/// Every record that names nobody and nothing of a household's, or that a bundle reads
/// names from another way: settings, secrets, times, ids, sentences and the stack itself.
const NAMELESS: &[&str] = &[
    "accepted",
    "acknowledged",
    "admission",
    "announce",
    "asking_faults",
    "autostart",
    "backups",
    "bandwidth",
    "baseline",
    "boot",
    "bundles",
    "catalogue",
    "companion",
    "conditions",
    "copying",
    "cover_hosts",
    "cross_seed",
    "device_key_metadata",
    "env_file",
    "expiring",
    "exports",
    "forwarded",
    "gate_read",
    "grants",
    "halted",
    "handoffs",
    "held_back",
    "hosted",
    "invitations",
    "journal_key",
    "keys_used",
    "materialised",
    "metrics",
    "metrics_dashboards",
    "metrics_renderer",
    "nonconforming",
    "notifications",
    "notify_events",
    "notify_secrets",
    "outbound",
    "outbox",
    "plugin_starting",
    "plugins",
    "quality",
    "quality_sync",
    "refusals",
    "repairs",
    "run_locks",
    "run_verdicts",
    "scheduled",
    "secrets",
    "secrets_files",
    "service_config",
    "settings",
    "setup_progress",
    "stack",
    "stack_listener",
    "storage_state",
    "subtitles",
    "subtitles_fetch",
    "tuned",
    "unconnected",
    "updates",
    "wakes",
];

/// Write `body` where `path` says, making the directories above it.
fn write(path: &Path, body: &Value) {
    let _ = path.parent().map(std::fs::create_dir_all);
    let _ = std::fs::write(path, body.to_string());
}

fn asked(paths: &Paths) {
    let asking = Asking {
        unit: Unit::Music(MusicUnit::Album),
        reference: "r1".to_owned(),
        name: "Hounds of Love".to_owned(),
        by: Some("Kate Bush".to_owned()),
        year: None,
        cover: None,
        member: "m1".to_owned(),
        at: STAMPED,
        standing: Standing::Waiting,
    };
    let _ = crate::collected::store::filed(&paths.asks(), &asking);
}

fn filed_as_owner(paths: &Paths) {
    let asker = json!({"member": "m3", "name": "Cosimo", "counts": 1, "asked_at": STAMPED});
    let kept = json!({
        "requests": [{
            "request": 7, "title": "593", "member": "m2", "name": "Bodil",
            "kind": Kind::Movies, "counts": 1, "at": STAMPED,
        }],
        "waiting": [{
            "number": 1, "kind": Kind::Movies, "title": "593", "called": "Solaris",
            "askers": [asker], "asked_at": STAMPED, "standing": Standing::Waiting,
        }],
        "beside": [{
            "requests": [7], "kind": Kind::Movies, "title": "1398", "called": "Stalker",
            "member": "m4", "name": "Dagny", "counts": 1, "asked_at": STAMPED,
            "standing": Standing::Waiting,
        }],
    });
    let kept: as_owner::Kept = serde_json::from_value(kept).unwrap_or_default();
    let _ = crate::settings::kept::changed(
        &paths.asked_as_owner(),
        &mut |held: &mut as_owner::Kept| {
            *held = kept.clone();
            Ok(())
        },
    );
}

fn let_in(paths: &Paths) {
    let record = crate::device_keys::Record {
        name: "Bodils tablet".to_owned(),
        public_key: String::new(),
        fingerprint: "aa".to_owned(),
        backing: Backing::Tee,
        app: String::new(),
        registered: STAMPED,
        under: String::new(),
        used: None,
        revoked: Some(STAMPED),
        browser: None,
    };
    let _ = crate::settings::kept::changed(
        &paths.device_keys(),
        &mut |held: &mut crate::device_keys::Kept| {
            held.keys = vec![record.clone()];
            Ok(())
        },
    );
}

fn woken(paths: &Paths) {
    let kept = json!({"endpoints": [{
        "name": "Cosimos fiets", "endpoint": "https://push.example", "p256dh": "", "auth": "",
        "registered": STAMPED,
    }]});
    let kept: crate::push::Kept = serde_json::from_value(kept).unwrap_or_default();
    let _ = crate::settings::kept::changed(
        &paths.push_endpoints(),
        &mut |held: &mut crate::push::Kept| {
            *held = kept.clone();
            Ok(())
        },
    );
}

fn minted(paths: &Paths) {
    let secret = Secret::mint(&Chance::repeating(vec![9; 32]));
    let member = Scope::Member {
        id: "m5".to_owned(),
        name: "Evander".to_owned(),
    };
    let keys = secret
        .iter()
        .flat_map(|secret| {
            [
                ("keukenscherm", Scope::Read),
                ("weerbericht", member.clone()),
            ]
            .map(|(name, scope)| {
                crate::keys::Record::minted(
                    name,
                    scope,
                    Purpose::Other,
                    secret,
                    STAMPED,
                    Minter::Operator,
                )
            })
        })
        .collect();
    let _ = crate::keys::Kept { keys }.keep(&paths.keys());
}

fn delivered(paths: &Paths) {
    let backend = Backend {
        id: "huisalarm".to_owned(),
        kind: BackendKind::Ntfy,
        url: "http://alerts.example".to_owned(),
        topic: None,
        chosen_by: ChosenBy::Operator,
        hosted: false,
        members: Some("Gezinsnieuws".to_owned()),
        receivers: Vec::new(),
        attempts: 1,
        delays: vec![1],
        proof: BackendProof::Unproven,
        testing: None,
        last: None,
        failures: Vec::new(),
        retry: None,
        owed: Vec::new(),
        added: 0,
    };
    let _ = crate::notify::backends::changed(&paths.notify_backends(), &mut |kept| {
        kept.backends = vec![backend.clone()];
        Ok(())
    });
}

fn journalled(paths: &Paths) {
    let kinds = [
        json!({
            "action": "cleaned", "kind": Kind::Movies, "title": "4", "name": "Nostalghia",
            "path": "/data/x", "plan": "p1", "rule": CleanupRule::PlayedAndIdle,
            "evidence": {"last_played": STAMPED, "finished": 1},
        }),
        json!({"action": "device-approved", "member": "Fenna"}),
        json!({"action": "device-key-registered", "name": "zolderlaptop", "backing": "tee"}),
        json!({"action": "push-endpoint-registered", "name": "halfaantal"}),
        json!({"action": "key-minted", "name": "weerstation", "scope": "read"}),
        json!({"action": "made", "path": "/data/y"}),
    ];
    let lines = kinds.map(|kind| {
        json!({"at": STAMPED, "operation": "test", "target": "test", "kind": kind}).to_string()
    });
    let _ = std::fs::write(paths.journal(), lines.join("\n"));
}

fn played(paths: &Paths) {
    let play = |title: &str, series: Option<&str>| {
        json!({
            "started": STAMPED, "heard": STAMPED, "account": "m1", "seconds": 60,
            "item": {"id": "1", "title": title, "series": series, "medium": Medium::Series},
        })
    };
    let day = json!({
        "plays": {
            "s1": play("Hello Ms Cobel", Some("Severance")),
            "s2": {"started": STAMPED, "heard": STAMPED, "seconds": 60},
        },
        "totals": {"plays": 2, "seconds": 120},
    });
    let days = paths.playback().join("days");
    write(&days.join("2026-08-17.json"), &day);
    write(&paths.playback().join("hidden.json"), &json!(["m1"]));
}

fn planned(paths: &Paths) {
    let plan = json!({"plan": {
        "id": "p1", "drawn": STAMPED, "reclaims": 1, "titles": [{
            "curator": "movies", "kind": Kind::Movies, "id": "4", "title": "Andrei Rublev",
            "candidates": [],
        }],
    }});
    write(&paths.cleanup().join("plans.json"), &plan);
}

fn healed(paths: &Paths) {
    let item = |title: &str, release: &str| {
        json!({
            "title": title, "service": "movies", "release": release, "class": "stalled",
            "why": "it stalled", "strikes": 3, "acts": [],
        })
    };
    let kept = json!({
        "latest": {"at": STAMPED, "items": [item("Offret", "Offret.1986.1080p-GRP")]},
        "runs": [{
            "at": STAMPED, "rehearsed": false,
            "items": [item("Zerkalo", "Zerkalo.1975.720p-GRP")],
        }],
    });
    write(&paths.healing(), &kept);
}

fn monitored(paths: &Paths) {
    let made = |target: &str, unconfigured: Value| {
        json!({
            "id": "1", "unconfigured": unconfigured,
            "asked": {
                "tag": "lemonfiber-x", "kind": "http", "target": target, "every_s": 60,
                "grace_s": null, "retries": 1,
            },
        })
    };
    let instead = json!({
        "wanted": "https://tuin.example/", "watches": "http://192.168.9.4:80/", "why": "no route",
    });
    let kept = json!({"made": {
        "door": made("https://oud.kuil.example/", Value::Null),
        "inside": made("http://movies:7878/ping", instead),
        "job": made("nightly", Value::Null),
    }});
    write(&paths.watcher(), &kept);
}

/// A household whose media server answers who its members are as `members` says.
fn asking(name: &str, members: Answer) -> (Ctx, Option<Paths>) {
    let transport = Fake::by_path(vec![(media::identity("household"), members)]);
    let mut ctx = moved_household(&format!("knowing-{name}"), transport);
    ctx.settings.stack_dir = ctx
        .settings
        .env_file
        .as_deref()
        .map(|env| env.with_file_name("stack"));
    let paths = crate::app::targets::layout(&ctx);
    (ctx.with_site(Renamed::called(Some("localhost"))), paths)
}

/// A media server holding an account for Aletta, and one Ilse was invited to.
fn answering() -> Answer {
    let members = [
        media::member("m1", "Aletta", true),
        media::member("m9", "Ilse", false),
    ];
    Answer::reply(200, crate::test_support::json(&members))
}

/// What `text` reads as with what is `known` replaced.
fn said(known: &Known, text: &str) -> String {
    known.names().replaced(text, Filenames::Replaced)
}

/// What a first page says was not all read.
fn unread(known: &Known) -> Vec<String> {
    known.unread().collect()
}

#[test]
fn every_record_kept_is_one_names_are_read_from_or_is_said_to_hold_none() {
    let read = SOURCES.iter().map(|source| source.accessor);
    let mut told: Vec<&str> = read.chain(NAMELESS.iter().copied()).collect();
    told.sort_unstable();
    let mut kept: Vec<&str> = every().map(|entry| entry.accessor).collect();
    kept.sort_unstable();
    assert_eq!(told, kept);
}

#[tokio::test]
async fn every_name_a_record_or_the_media_server_holds_is_replaced_by_its_kind() {
    let (ctx, paths) = asking("all", answering());
    assert!(paths.is_some(), "nowhere to keep a record");
    for source in &SOURCES {
        let _ = paths.as_ref().map(source.written);
    }

    let known = known(&ctx).await;

    assert_eq!(unread(&known), Vec::<String>::new());
    let held = SOURCES.iter().flat_map(|source| source.holds);
    for (name, kind) in held.chain(&[("Aletta", "member"), ("Ilse", "member")]) {
        let said = said(&known, name);
        assert!(said.starts_with(&format!("<{kind}-")), "{name}: {said}");
    }
}

#[tokio::test]
async fn a_record_that_cannot_be_read_is_named_by_its_kinds_and_the_rest_is_replaced() {
    for source in &SOURCES {
        let (ctx, paths) = asking(&format!("damaged-{}", source.accessor), answering());
        let _ = paths.as_ref().map(source.at).map(|path| {
            let _ = path.parent().map(std::fs::create_dir_all);
            std::fs::write(path, "not a record\nnor is this\n")
        });

        let known = known(&ctx).await;

        let gaps = unread(&known).join("\n");
        for (_, kind) in source.holds {
            assert!(gaps.contains(kind), "{}: {gaps}", source.accessor);
        }
        assert_eq!(said(&known, "Aletta"), "<member-1>", "{}", source.accessor);
    }
}

#[tokio::test]
async fn a_record_that_cannot_be_read_is_said_with_its_place_and_why() {
    let (ctx, paths) = asking("said-why", answering());
    let _ = paths
        .as_ref()
        .map(|paths| std::fs::write(paths.healing(), "not a record"));

    let gaps = unread(&known(&ctx).await).join("\n");

    assert!(gaps.contains("healing.json"), "{gaps}");
    assert!(gaps.contains("so not all titles could be read"), "{gaps}");
}

#[tokio::test]
async fn a_household_whose_records_have_no_place_is_said_to_be_unread() {
    let mut ctx = a_context().build();
    ctx.settings.env_file = None;
    ctx.archives = None;
    assert!(crate::app::targets::layout(&ctx).is_none());

    let gaps = unread(&known(&ctx).await).join("\n");

    assert!(gaps.contains(super::NOWHERE), "{gaps}");
    for kind in ["members", "devices", "alert endpoints", "titles"] {
        assert!(gaps.contains(kind), "{kind}: {gaps}");
    }
}

#[tokio::test]
async fn a_media_server_that_refuses_is_said_to_have_refused() {
    let (ctx, _) = asking("refusing", Answer::reply(401, "{}"));

    let gaps = unread(&known(&ctx).await).join("\n");

    assert!(gaps.contains("would not say who its members are"), "{gaps}");
    assert!(!gaps.contains("once it is running"), "{gaps}");
}

#[tokio::test]
async fn damaged_settings_are_said_to_leave_addresses_in() {
    let (ctx, paths) = asking("damaged-settings", answering());
    let _ = paths
        .as_ref()
        .map(|paths| std::fs::write(paths.settings(), "not settings"));

    let gaps = unread(&known(&ctx).await).join("\n");

    assert!(gaps.contains("not all addresses could be read"), "{gaps}");
}

#[tokio::test]
async fn a_machine_that_does_not_say_its_name_is_said_to() {
    let (ctx, _) = asking("unnamed", answering());
    let ctx = ctx.with_site(Renamed::called(None));

    let gaps = unread(&known(&ctx).await).join("\n");

    assert!(gaps.contains(super::UNNAMED), "{gaps}");
}

#[tokio::test]
async fn whose_home_the_files_are_in_is_replaced_in_every_path() {
    let (mut ctx, _) = asking("at-home", answering());
    ctx.settings.data_root = Some(PathBuf::from("/home/joop/media"));

    let known = known(&ctx).await;

    assert_eq!(
        said(
            &known,
            "The data location /home/joop/media could not be reached"
        ),
        "The data location /home/<member-1>/media could not be reached"
    );
}

/// What stands in the logs of a stack whose member and title are known.
const LOGGED: &str = "\u{1b}[32mAletta\u{1b}[0m asked for Hounds of Love";

/// A household with a title asked for, whose request service logs [`LOGGED`].
fn logging(name: &str) -> Ctx {
    let (mut ctx, paths) = asking(name, answering());
    let _ = paths.as_ref().map(asked);
    ctx.seams.engine = Arc::new(media::running().saying("seerr", LOGGED));
    ctx.with_random(Arc::new(Chance::cycling()))
}

#[tokio::test]
async fn a_bundle_holds_no_name_lemonfiber_knows() {
    let mut ctx = logging("bundled");
    ctx.settings.data_root = Some(PathBuf::from("/home/joop/media"));
    let files = lemonfiber_fixtures::remembering::Remembering::default();
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    files.put(
        &env,
        "# Alettas nas is for Aletta\nDATA_ROOT=/home/joop/media\n",
    );
    let ctx = ctx.with_filesystem(Arc::new(files));

    let bundle = collect(&ctx, "0.20.0", &Wanted::default()).await;

    let held = |name: &str| {
        let pieces = bundle.iter().flat_map(|bundle| &bundle.pieces);
        pieces
            .filter(|piece| piece.name == name)
            .map(|piece| piece.body.clone())
            .collect::<String>()
    };
    let (logs, settings) = (held("logs.txt"), held("configuration.env"));
    assert!(logs.contains("<member-"), "{logs}");
    assert!(logs.contains("<title-"), "{logs}");
    assert!(settings.contains("is for <member-"), "{settings}");
    assert!(settings.contains("DATA_ROOT=/home/<member-"), "{settings}");
    let pieces = bundle.iter().flat_map(|bundle| &bundle.pieces);
    for piece in pieces {
        for name in ["Aletta ", "Hounds of Love", "joop"] {
            assert!(!piece.body.contains(name), "{}: {}", piece.name, piece.body);
        }
    }
}

#[tokio::test]
async fn an_export_holds_no_name_lemonfiber_knows() {
    use crate::app::surfacing::Answer as Surfaced;
    use crate::app::{dispatch, Command, Exporting, Outcome, Surfacing};

    let ctx = logging("exported");
    let files = Arc::new(lemonfiber_fixtures::remembering::Remembering::default());
    let ctx = ctx.with_filesystem(Arc::clone(&files) as Arc<_>);
    let asked = Command::Surface(Surfacing::Export(Exporting::Shown {
        text: format!("seerr | {LOGGED}"),
        written: 1,
    }));

    let answered = dispatch(asked, &ctx).await;

    let Ok(Outcome::Surfaced(Surfaced::Exported(exported))) = answered else {
        unreachable!("nothing was exported: {answered:?}")
    };
    let written = files.at(Path::new(&exported.path)).unwrap_or_default();
    assert!(written.contains("<member-1>"), "{written}");
    assert!(written.contains("asked for <title-1>"), "{written}");
    assert!(!written.contains("Aletta"), "{written}");
    assert!(!written.contains("Hounds of Love"), "{written}");
}

#[tokio::test(start_paused = true)]
async fn a_media_server_that_hangs_is_waited_for_no_longer_than_its_limit() {
    let (ctx, paths) = asking("hanging", Answer::Hanging);
    let _ = paths.as_ref().map(played);
    let began = tokio::time::Instant::now();

    let known = known(&ctx).await;

    assert_eq!(began.elapsed().as_secs(), ANSWERS_WITHIN.as_secs());
    assert_eq!(
        unread(&known),
        [
            "the media server did not say who its members are, so their names can still be in it. \
             Ask again once it is running"
        ]
    );
    assert_eq!(said(&known, "played Severance"), "played <title-1>");
}

#[tokio::test(start_paused = true)]
async fn a_bundle_is_made_where_the_media_server_does_not_answer_in_time() {
    let (ctx, _) = asking("late", Answer::Late);
    let ctx = ctx.with_random(Arc::new(Chance::cycling()));

    let bundle = collect(&ctx, "0.20.0", &Wanted::default()).await;

    let page = bundle.as_ref().map(Contents::manifest).unwrap_or_default();
    assert!(page.contains("did not say who its members are"), "{page}");
    assert!(page.contains("platform.txt"), "{page}");
}

#[tokio::test]
async fn a_stack_that_cannot_be_read_leaves_nobody_to_ask_for_its_members() {
    let (mut ctx, _) = asking("unreadable", answering());
    ctx.stack = nowhere();

    let known = known(&ctx).await;

    assert_eq!(said(&known, "Aletta"), "Aletta");
    assert!(unread(&known)
        .join("\n")
        .contains("the stack could not be read"));
}

/// A stack still running its media server as its own service, on an engine that says it is
/// `running` or knows of nothing.
async fn unmoved(running: bool) -> String {
    let engine = if running {
        Reporting::holding(&LIBRARY, Lifecycle::Running, Health::Healthy)
    } else {
        Reporting::absent()
    };
    let ctx = a_context().engine(Arc::new(engine)).build();
    unread(&known(&ctx).await).join("\n")
}

#[tokio::test]
async fn a_media_server_not_yet_a_plugin_is_said_with_the_update_that_makes_it_one() {
    let said = unmoved(true).await;
    assert!(said.contains("until it runs as a plugin"), "{said}");
    assert!(
        said.contains("Running lemonfiber update stack moves it"),
        "{said}"
    );
}

#[tokio::test]
async fn a_media_server_nothing_can_be_done_about_is_said_to_leave_its_members_in() {
    let said = unmoved(false).await;
    assert!(said.lines().any(|line| line == super::UNASKABLE), "{said}");
    assert!(!said.contains("lemonfiber update stack"), "{said}");
}

#[tokio::test]
async fn where_the_household_reaches_this_machine_is_replaced_and_its_own_loopback_is_not() {
    let (ctx, _) = asking("addresses", answering());
    let mut ctx = ctx.with_site(Renamed::called(Some("kelder-nas.local")));
    ctx.settings.household_host = Some("192.168.7.20".to_owned());
    ctx.settings.household_domain = Some("kuil.example".to_owned());
    ctx.settings.events_address = Some("https://meldingen.example:8443".to_owned());
    let _ = ctx
        .settings
        .env_file
        .as_deref()
        .map(|env| std::fs::write(env, "LAN_BIND=10.1.2.3\n"));

    let known = known(&ctx).await;

    for address in [
        "192.168.7.20",
        "kuil.example",
        "meldingen.example",
        "kelder-nas.local",
        "kelder-nas",
        "10.1.2.3",
    ] {
        assert_eq!(said(&known, address), "<address-1>", "{address}");
    }
}

#[tokio::test]
async fn an_address_every_machine_has_is_no_name_of_this_one() {
    let (ctx, _) = asking("loopback", answering());
    let mut ctx = ctx.with_site(Renamed::called(Some("localhost")));
    ctx.settings.household_host = Some("127.0.0.1".to_owned());
    let _ = ctx
        .settings
        .env_file
        .as_deref()
        .map(|env| std::fs::write(env, "LAN_BIND=0.0.0.0\n"));

    let known = known(&ctx).await;

    let line = "bound to 0.0.0.0, reached at http://127.0.0.1:80 and http://localhost:80";
    assert_eq!(said(&known, line), line);
}

#[tokio::test]
async fn settings_that_cannot_be_read_leave_the_addresses_in_them_unread() {
    let (mut ctx, _) = asking("unset", answering());
    let _ = ctx.settings.env_file.as_deref().map(|env| {
        let _ = std::fs::remove_file(env);
        std::fs::create_dir_all(env)
    });
    assert!(unread(&known(&ctx).await).join("\n").contains("addresses"));

    ctx.settings.env_file = None;
    assert!(!unread(&known(&ctx).await).join("\n").contains("addresses"));
}
