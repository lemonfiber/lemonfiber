//! The reports the renderer tests are written against.
//!
//! Shared because several renderers are proven against the same shapes, and a
//! fixture copied per module is a fixture that drifts per module.

use lemonfiber_core::changelog::{Notes, Record};
use lemonfiber_core::docker::{Criticality, Service, State};
use lemonfiber_core::model::{
    AnnounceReport, AnnounceState, ClientStanding, CrossSeedReport, CrossSeedState, FormReport,
    FormsReport, LifecycleReport, MusicChoice, PresetChoice, Proof, ProofState, SupervisionReport,
    TraceReport, VersionReport,
};
use lemonfiber_core::seed::{
    Assessment as SeedAssessment, Report as SeedReport, Severity as SeedSeverity,
    State as SeedState, Wiring,
};
use lemonfiber_core::stack::closure::{Dropped, Plan};
use lemonfiber_error::{Code, Problem, Remedy};
use lemonfiber_words::glossary::{explain, Term};

/// One wiring in the given state, with no severity raised.
pub(super) fn wiring(connection: &str, state: SeedState) -> Wiring {
    Wiring {
        connection: connection.to_owned(),
        state,
        severity: SeedSeverity::Informational,
    }
}

/// A seed report over the given wirings, with drift assessable.
pub(super) fn seed_report(wirings: Vec<Wiring>) -> SeedReport {
    SeedReport {
        wirings,
        assessment: SeedAssessment::Assessed,
        rehearsed: false,
        unstopped: Vec::new(),
        stopped: Vec::new(),
    }
}

/// A problem carrying one remedy, for the diagnosis renderers.
pub(super) fn a_problem() -> Problem {
    Problem::new(
        Code::new("TEST"),
        "it broke",
        "nothing will import",
        Remedy::new("restart it").with_detail("docker compose restart"),
    )
}

/// One service in the given state.
pub(super) fn service(id: &str, state: State, exit: Option<i32>) -> Service {
    Service {
        id: id.to_owned(),
        name: format!("{id} service"),
        describes: format!("what {id} is for"),
        profile: "media".to_owned(),
        forms: Vec::new(),
        state,
        criticality: Criticality::Core,
        exit,
        depends_on: Vec::new(),
    }
}

/// A preset choice, transcoding warning off unless asked for.
pub(super) fn preset(needs_transcoding_here: bool) -> PresetChoice {
    PresetChoice {
        scope: "everything".to_owned(),
        preset: "Balanced".to_owned(),
        means: "1080p".to_owned(),
        resolution: "1080p".to_owned(),
        size_per_hour: "3 GB".to_owned(),
        transcoding: "direct play".to_owned(),
        needs_transcoding_here,
    }
}

/// An audio-format choice.
pub(super) fn music_pick() -> MusicChoice {
    MusicChoice {
        scope: "music".to_owned(),
        format: "FLAC".to_owned(),
        means: "lossless".to_owned(),
        targets: "albums".to_owned(),
        size_per_hour: "400 MB".to_owned(),
        note: "large".to_owned(),
    }
}

/// A trace of a matched item, with nothing else claimed.
pub(super) fn a_trace() -> TraceReport {
    TraceReport {
        item: "The Expanse".to_owned(),
        matched: true,
        ..TraceReport::default()
    }
}

/// A version report naming a reachable compose.
pub(super) fn a_version() -> VersionReport {
    VersionReport {
        binary: "0.4.0".to_owned(),
        supported_schema: vec![1],
        stack: "1.2.3".to_owned(),
        compose: Some("2.29".to_owned()),
        attestation_status: Some(lemonfiber_core::instant::Instant::from_seconds(
            1_791_852_344,
        )),
        changelog: notes("0.4.0"),
    }
}

/// The newest of a record of three releases, a file each and an index each, which is
/// enough for every shape one can take.
///
/// `0.4.0` changed something somebody asked for and says what to do first; `0.3.1` is a patch, withdrawn,
/// with the reason; `0.3.0` changed nothing an operator would notice. Written here
/// rather than taken from the record this build carries, because a renderer test
/// asserting against the real history would be a test that has to be rewritten
/// every time a release is cut.
///
/// One entry of `0.4.0` cites an identifier the index does not hold. A record
/// written by an older generator can do that, and what a renderer does with it is
/// worth pinning: the change still shipped, so the line stays and says what it said.
const NEWEST: &str = r##"{
  "version": "0.4.0", "tag": "v0.4.0", "released_on": "2026-04-01",
  "delivers": "Seeing what is happening", "patches": null, "carried": null,
  "withdrawn": null, "user_facing": true,
  "notices": ["Go back to 0.3.0 first.", "Run no update by hand."],
  "groups": [
    {"title": "New", "entries": [
      {"summary": "The panel shows the forwarded port",
       "requirements": ["C2-R4", "C2-R9"], "reference": "#42"},
      {"summary": "One the record keeps no requirement for",
       "requirements": ["Z9-R1"]}
    ]},
    {"title": "Maintenance", "entries": [
      {"summary": "Bump a dependency", "requirements": []}
    ]}
  ]
}"##;

/// The requirements [`NEWEST`] cites, as its index holds them.
const NEWEST_INDEX: &str = r#"{
  "C2-R4": {"feature": "VPN verification", "url": "https://example.test/c2"},
  "C2-R9": {"feature": "VPN verification", "withdrawn": true}
}"#;

/// The patch in [`NEWEST`]'s record.
const PATCH: &str = r#"{
  "version": "0.3.1", "tag": "v0.3.1", "released_on": "2026-03-14",
  "delivers": null, "patches": "0.3.0", "carried": null,
  "withdrawn": "the installer shipped a broken pin", "user_facing": true,
  "groups": [{"title": "Fixed", "entries": [
    {"summary": "Put the broken pin back", "requirements": ["A1-R2"]}
  ]}]
}"#;

/// The requirements [`PATCH`] cites, as its index holds them.
const PATCH_INDEX: &str = r#"{
  "A1-R2": {"feature": "Prerequisites", "url": "https://example.test/a1"}
}"#;

/// The release in [`NEWEST`]'s record that changed nothing an operator would notice.
const QUIET: &str = r#"{
  "version": "0.3.0", "tag": "v0.3.0", "released_on": "2026-03-01",
  "delivers": null, "patches": null, "carried": null, "withdrawn": null,
  "user_facing": false,
  "groups": [{"title": "Maintenance", "entries": [
    {"summary": "Move the modules about", "requirements": []}
  ]}]
}"#;

/// What that record tells a build of the named version.
pub(crate) fn notes(running: &str) -> Notes {
    Notes::told(
        Record::read(&[
            ("0.4.0.json", NEWEST),
            ("0.4.0.requirements.json", NEWEST_INDEX),
            ("0.3.1.json", PATCH),
            ("0.3.1.requirements.json", PATCH_INDEX),
            ("0.3.0.json", QUIET),
            ("0.3.0.requirements.json", "{}"),
        ])
        .as_ref(),
        running,
    )
}

/// One glossary entry, with every part of one filled.
///
/// Taken from the table rather than written out. The entry that has every part is
/// the one that records what another service calls the same thing, and this product
/// writes those words nowhere but the table.
pub(super) fn a_term() -> Term {
    explain("indexer").copied().unwrap_or(Term {
        word: "word",
        short: "what it is for.",
        deep: None,
        also_called: &[],
        forms: &[],
    })
}

/// A watch that ended having stopped its forms.
pub(super) fn a_watch() -> SupervisionReport {
    SupervisionReport {
        rehearsed: false,
        forms: vec!["media".to_owned()],
        reason: "the data location went away".to_owned(),
        stopped: true,
        services: Vec::new(),
        unstopped: Vec::new(),
        outside: Vec::new(),
        would: None,
    }
}

/// Two forms: one that combines and one that does not, which is the whole of what a
/// listing has to tell apart.
pub(super) fn some_forms() -> FormsReport {
    FormsReport {
        forms: vec![
            FormReport {
                id: "search".to_owned(),
                name: "Search".to_owned(),
                description: "Find things. Only the indexers and the proxy run.".to_owned(),
                composable: true,
            },
            FormReport {
                id: "everything".to_owned(),
                name: "Everything".to_owned(),
                description: "The whole stack.".to_owned(),
                composable: false,
            },
        ],
    }
}

/// A resolved plan naming one form, which holds one profile of the same name.
///
/// A form and a profile sharing a name is not how a real stack reads. A fixture
/// that made them differ would put two arbitrary names into every assertion
/// written against it, and the assertions are about neither.
pub(crate) fn a_plan(name: &str, dropped: Vec<Dropped>) -> Plan {
    Plan {
        forms: vec![name.to_owned()],
        profiles: [name.to_owned()].into_iter().collect(),
        services: vec!["sonarr".to_owned()],
        dropped,
        filtered: Vec::new(),
        footprint: lemonfiber_core::stack::closure::Footprint::default(),
        running: lemonfiber_core::stack::closure::Running::Unasked,
        vanished: Vec::new(),
        installing: Vec::new(),
        restarts: Vec::new(),
        offer: None,
    }
}

/// A lifecycle report over that plan, with everything else left quiet.
///
/// Shared across the renderer, the exit codes and the plan itself, because all
/// three are written against the same shape and a fixture per module is a
/// fixture that drifts per module.
///
/// The quiet status is a clean exit rather than no status at all. A report carrying
/// no status was either a rehearsal or a process that was signalled, and both are
/// things a test should have to ask for — a default that meant "signalled" would put
/// a failure into every test written about something else.
pub(crate) fn a_lifecycle(action: &str, plan: Plan) -> LifecycleReport {
    LifecycleReport {
        action: action.to_owned(),
        plan,
        command: Vec::new(),
        rehearsed: false,
        status: Some(0),
        compose_said: None,
        down: Vec::new(),
        services: Vec::new(),
        condition: None,
        stack_edits: Vec::new(),
        port_conflicts: Vec::new(),
        forwarding: None,
        secured: None,
        watched: None,
        switched: None,
        held: None,
        offer: None,
        unvetted: None,
        moves: Vec::new(),
        installing: Vec::new(),
        restarts: Vec::new(),
        swept: Vec::new(),
        networks_created: Vec::new(),
        networks_recreated: Vec::new(),
        created_again: Vec::new(),
        passing: None,
        unwatched: None,
        left_over: Vec::new(),
        still_going: Vec::new(),
        fencing: None,
        unfenced: Vec::new(),
        narrowed: None,
        outside_fence: Vec::new(),
        unegressed: Vec::new(),
        waiting: Vec::new(),
        rendering: None,
        unrendered: Vec::new(),
        guards: Vec::new(),
        unsettled: Vec::new(),
        forwarded: None,
        first: lemonfiber_core::model::FirstStart::default(),
    }
}

/// Whether `said` draws `text` as a code on the lines straight under `label`.
pub(crate) fn drawn_under(said: &str, label: &str, text: &str) -> bool {
    let lines: Vec<&str> = said.lines().collect();
    super::qr::rows(text, crate::say::folding()).is_some_and(|rows| {
        lines.iter().enumerate().any(|(at, line)| {
            *line == label
                && rows
                    .iter()
                    .enumerate()
                    .all(|(n, row)| lines.get(at + 1 + n) == Some(&format!("  {row}").as_str()))
        })
    })
}

/// A proof that held.
pub(crate) fn working() -> Proof {
    Proof {
        state: ProofState::Working,
        checked: Some(1_800_000_000),
        against: "a match searched again".to_owned(),
        why: None,
    }
}

/// Cross-seeding by `cross-seed` standing at `state`, with nothing read and no pass asked.
pub(crate) fn crossing(state: CrossSeedState) -> CrossSeedReport {
    CrossSeedReport {
        state,
        tool: "cross-seed".to_owned(),
        proof: working(),
        pass: None,
        items: Vec::new(),
        client: ClientStanding::Accepted,
        indexers: Vec::new(),
        unread: Vec::new(),
        searched: None,
        testing: false,
        rehearsed: false,
    }
}

/// Announce-driven grabbing by `autobrr` standing at `state`, with nothing read.
pub(crate) fn announcing(state: AnnounceState) -> AnnounceReport {
    AnnounceReport {
        state,
        watcher: "autobrr".to_owned(),
        proof: working(),
        channels: Vec::new(),
        filters: Vec::new(),
        leaving: Vec::new(),
        choices: None,
        held: Vec::new(),
        unparsed: 0,
        destinations: Vec::new(),
        unread: Vec::new(),
        reloaded: None,
        replayed: None,
        filtered: None,
        rehearsed: false,
    }
}

/// An announce filter lemonfiber keeps.
pub(crate) fn announce_rule() -> lemonfiber_core::ports::service::AnnounceRule {
    lemonfiber_core::ports::service::AnnounceRule {
        id: "a".to_owned(),
        name: "films".to_owned(),
        enabled: true,
        trackers: vec!["tracker".to_owned()],
        destination: "Films".to_owned(),
        cap: lemonfiber_core::ports::service::RuleCap {
            grabs: 5,
            per: lemonfiber_core::ports::service::CapPer::Day,
        },
        wants: lemonfiber_core::ports::service::AnnounceWants::default(),
        priority: 0,
        original: None,
    }
}
