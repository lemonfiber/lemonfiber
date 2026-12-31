//! The surface's rendering, kept apart from the CLI wiring and orchestration.
//!
//! `main` decides what to run and hands the outcome here; this module decides only how
//! it reads. One renderer per answer, for a person or for a script, with no parsing or
//! dispatching mixed in, so a report's shape and the command line's change apart.
//!
//! Every renderer *builds* its lines and one printer at the edge puts them on the
//! terminal, so rendering is a value a test asserts on rather than a side effect it can
//! only watch, and the words an operator reads are held to the same standard as the rest.

#[cfg(test)]
pub(crate) mod fixtures;

mod admitting;
mod again;
mod alerts;
mod archive;
mod bandwidth;
mod booted;
mod catalogue;
mod changelog;
mod clients;
mod companion;
mod config;
mod copying;
mod credentials;
mod doctor;
pub(crate) mod door;
mod down;
pub(crate) mod downloads;
mod first;
pub(crate) mod glossary;
mod held;
mod history;
pub(crate) mod host;
mod hosting;
mod invitation;
mod keys;
mod left_over;
pub(crate) mod logs;
mod low;
mod marked;
mod migration;
pub(crate) mod moving;
mod news;
mod notifying;
mod outbound;
mod overlay;
mod playing;
pub(crate) mod plugin;
mod provenance;
pub(crate) mod qr;
mod quality;
mod queue;
mod ran;
mod reconfigure;
mod removal;
pub(crate) mod repair;
mod seed;
mod self_update;
mod settled;
mod space;
pub(crate) mod stack;
mod stored;
mod stores;
mod trace;
mod uninstall;
pub(crate) mod update;
mod upkeep;
mod viewing;
mod waiting;
pub(crate) mod walkthrough;
mod watcher;
mod wiring;
mod wishing;

pub(crate) use wiring::typed;

use lemonfiber_core::app::Outcome;
use lemonfiber_core::model::{FormsReport, VersionReport, WizardReport};
use lemonfiber_core::wizard::Phase;
use lemonfiber_core::PRODUCT;
use quality::media_held;

/// What stands in for an answer that could not be turned into JSON.
pub(crate) const UNRENDERABLE: &str = "this answer could not be rendered as JSON";

/// The lines an answer renders to, in order.
///
/// Built rather than printed so a renderer returns something a test can read back. The
/// terminal is reached in one place, at the edge, which also means nothing here has to
/// care whether it is being rendered for a person or for an assertion.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Lines {
    /// The lines themselves, in order.
    said: Vec<String>,
    /// Whether these are for something that will parse them rather than read them.
    ///
    /// Carried by the lines rather than passed to whoever prints them, because the
    /// renderer that built them is the only one that knows, and every `print` call
    /// site would otherwise have to be told and could be told wrong.
    parsed: bool,
    /// The codes among them, for a screen that has to draw one whole or not at all.
    codes: Vec<Coded>,
}

/// Something given out among the lines as a code for a camera: a link, most often.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Coded {
    /// What the code holds.
    pub(crate) text: String,
    /// What is said over the code, where anything is.
    pub(crate) label: Option<String>,
    /// The code as it is drawn, or nothing where the text is too long for one.
    pub(crate) drawn: Vec<String>,
    /// The first of the lines it is drawn on.
    pub(crate) at: usize,
}

impl Lines {
    /// Lines for something that will parse them, which go out exactly as produced.
    pub(crate) fn for_a_parser() -> Self {
        Self {
            parsed: true,
            ..Self::default()
        }
    }

    /// One line.
    ///
    /// Made plain on the way in, because most of what is shown here came from
    /// somewhere else — a release name from an indexer, a failure message from a
    /// curator — and a terminal reads a control character in the middle of one as an
    /// instruction. One place rather than at each caller: a line that skipped it
    /// would be the one carrying the name somebody chose.
    pub(crate) fn put(&mut self, line: impl Into<String>) {
        let line = line.into();
        if self.parsed {
            self.said.push(line);
            return;
        }
        self.said.push(lemonfiber_words::text::plain(&line));
    }

    /// A remedy: what to do, and where to look when that helps.
    ///
    /// One shape wherever a remedy is shown, so the diagnosis, a repair's escalation and
    /// anything after them cannot drift on how an action and its detail sit together.
    pub(crate) fn remedy(&mut self, remedy: &lemonfiber_error::Remedy, indent: &str) {
        self.put(format!("{indent}→ {}", remedy.action));
        if let Some(detail) = &remedy.detail {
            self.put(format!("{indent}  {detail}"));
        }
    }

    /// A blank line, then the given one — the separated closing remark most answers end
    /// on, kept as one call so the spacing is uniform rather than re-decided each time.
    pub(crate) fn spaced(&mut self, line: impl Into<String>) {
        self.said.push(String::new());
        self.put(line);
    }

    /// Text that already carries its own line breaks — a diff — split into the lines it
    /// is made of, so a block and a built line are the same kind of thing from here on.
    pub(crate) fn block(&mut self, text: &str) {
        // Its own line breaks are what makes it a block, so those are kept and the
        // lines they separate are made plain the same way any other line is.
        for line in text.lines() {
            self.put(line);
        }
    }

    /// Everything another renderer built, appended.
    pub(crate) fn extend(&mut self, other: Self) {
        let before = self.said.len();
        self.codes.extend(other.codes.into_iter().map(|code| Coded {
            at: code.at.saturating_add(before),
            ..code
        }));
        self.said.extend(other.said);
    }

    /// `text` as a code of these rows under `label`, drawn from the next line on.
    fn coded(&mut self, label: Option<&str>, text: &str, drawn: Vec<String>) {
        self.codes.push(Coded {
            text: text.to_owned(),
            label: label.map(str::to_owned),
            drawn: drawn.clone(),
            at: self.said.len(),
        });
        for row in drawn {
            self.put(row);
        }
    }

    /// The codes among the lines, in the order they are drawn.
    pub(crate) fn codes(&self) -> &[Coded] {
        &self.codes
    }

    /// The lines as one piece of text, for a test to read, for a diff to compare,
    /// and for the footnote block to find its own report's words in.
    pub(crate) fn text(&self) -> String {
        self.said.join("\n")
    }

    /// Put them on the terminal. The one place this crate reaches stdout.
    pub(crate) fn print(&self) {
        for line in &self.said {
            if self.parsed {
                crate::say::emitted(line);
            } else {
                crate::say::said(line);
            }
        }
    }

    /// Put them on the error stream — what an operator is told about a refusal,
    /// which belongs beside the answer rather than in it.
    pub(crate) fn eprint(&self) {
        for line in &self.said {
            if self.parsed {
                crate::say::refused(line);
            } else {
                crate::say::complained(line);
            }
        }
    }
}

/// Render an outcome, for a person or for a script, one renderer per answer: what a
/// version report owes an operator and what a lifecycle report owes them are different questions.
pub(crate) fn render(outcome: &Outcome, json: bool) {
    answer(outcome, json).print();
}

/// The lines one outcome renders to — the whole of this module's decision-making, kept
/// apart from the printing so it can be read back rather than only watched.
fn answer(outcome: &Outcome, json: bool) -> Lines {
    if json {
        return machine_readable(outcome);
    }
    let mut lines = shaped(outcome);
    // An explanation is not a report that used a word; it is the word. A footnote
    // under it would explain the same word a second time and point at the command
    // that had just been run.
    if matches!(outcome, Outcome::Word(_) | Outcome::Glossary(_)) {
        return lines;
    }
    // Built from the finished report rather than by each renderer, because what a
    // report explains is a property of what it ended up saying — a renderer that
    // had to remember to do this would be a renderer that could forget. After the
    // `json` return, never before it: a footnote is prose for a person, and appending
    // it to a machine-readable answer would corrupt the one thing that answer exists to be.
    let notes = glossary::footnotes(&lines.text(), glossary::wanted(), glossary::known());
    lines.extend(notes);
    lines
}

/// The lines one outcome renders to, before anything is said about its words.
///
/// Reached by the dashboard as well as by the printer, so a question asked at a
/// screen is answered in the words the same request typed at a prompt is. The
/// footnotes are not part of it: a report ends and can put its words underneath
/// itself, and a screen that never ends explains them on a keypress instead.
pub(crate) fn shaped(outcome: &Outcome) -> Lines {
    match outcome {
        Outcome::Version(report) => versions(report),
        Outcome::Forms(report) => forms(report),
        Outcome::Preview(plan) => stack::preview(plan),
        Outcome::Config(report) => config::settings(report),
        Outcome::Alerts(report) => alerts::alerts(report),
        Outcome::History(report) => history::history(report),
        Outcome::Migration(report) => migration::migration(report),
        Outcome::Adoption(report) => migration::adoption(report),
        Outcome::Beside(report) => migration::beside(report),
        Outcome::Replacement(report) => migration::replacement(report),
        Outcome::Import(report) => migration::carried(report),
        Outcome::Quality(_) | Outcome::Music(_) | Outcome::Subtitles(_) => media_held(outcome),
        Outcome::Upgrade(report) => quality::upgrade(report),
        Outcome::Trace(_) | Outcome::Household(_) | Outcome::Stuck(_) => trace::traced(outcome),
        Outcome::Held(report) => held::held(report),
        Outcome::Playing(report) => playing::playing(report),
        Outcome::Title(report) => viewing::title(report),
        Outcome::PartWay(report) => viewing::part_way(report),
        Outcome::Granted(report) => viewing::grant(report),
        Outcome::Watched(_) | Outcome::ViewingHistory(_) => viewing::watching(outcome),
        Outcome::Channels(report) => viewing::channels(report),
        Outcome::Guide(report) => viewing::guide(report),
        Outcome::Tuned(report) => viewing::tuned(report),
        Outcome::Play(_) | Outcome::Approved(_) | Outcome::Renewed(_) => viewing::played(outcome),
        Outcome::SubtitleFlagged(_) | Outcome::SubtitleLanguages(_) => viewing::subtitled(outcome),
        Outcome::Askable(report) => wishing::askable(report),
        Outcome::AskableKinds(report) => wishing::kinds(report),
        Outcome::Asked(report) => wishing::asked(report),
        Outcome::Hosting(report) => hosting::hosting(report),
        Outcome::FrontDoor(report) => door::front_door(report),
        Outcome::Stack(report) => hosting::underneath(report),
        Outcome::Settled(report) => settled::settled(report),
        Outcome::News(report) => news::news(report),
        Outcome::Boot(report) => booted::booted(report),
        Outcome::Ran(report) => ran::ran(report),
        Outcome::Watcher(_)
        | Outcome::Automations(_)
        | Outcome::CrossSeed(_)
        | Outcome::Announce(_)
        | Outcome::PlaybackStats(_)
        | Outcome::Cleanup(_)
        | Outcome::Metrics(_)
        | Outcome::MetricsDashboard(_) => watcher::beside(outcome),
        Outcome::Queue(report) => queue::queue(report),
        Outcome::Word(term) => glossary::explanation(term),
        Outcome::Glossary(listed) => glossary::vocabulary(listed),
        Outcome::Clients(all) => clients::guidance(all),
        Outcome::Invitation(_)
        | Outcome::AdministratorReset(_)
        | Outcome::DeviceShutOut(_)
        | Outcome::Handoff(_) => invitation::offered(outcome),
        Outcome::Pairing(_) | Outcome::Certificate(_) => companion::paired(outcome),
        Outcome::Minted(_) | Outcome::KeyClaim(_) => keys::made(outcome),
        Outcome::Keys(_) | Outcome::DeviceKey(_) => keys::kept(outcome),
        Outcome::DeviceKeys(_) | Outcome::DeviceKeyMetadata(_) => keys::device_keyed(outcome),
        Outcome::PushEndpoint(report) => keys::pushed(report),
        Outcome::PushEndpoints(_) | Outcome::PushKey(_) | Outcome::Wake(_) => keys::waking(outcome),
        Outcome::Notify(report) => notifying::backends(report),
        Outcome::NotifyMine(report) => notifying::mine(report),
        Outcome::Removal(report) => removal::removal(report),
        Outcome::Outbound(report) => outbound::leaving(report),
        Outcome::Plugins(report) => plugin::installs(report),
        Outcome::Password(_) => crate::ui::password::shown(),
        Outcome::WalkthroughOffer(why) => walkthrough::offer(*why),
        Outcome::Logs(read) => logs::read(read.lines),
        Outcome::InFlight(report) => downloads::in_flight(report),
        Outcome::Served(report) => companion::served(report),
        Outcome::Surfaced(answer) => companion::surfaced(answer),
        Outcome::Admitting(answer) => admitting::answered(answer),
        Outcome::PluginCatalogue(report) => plugin::offered::listed(report),
        Outcome::PluginClaims(read) => plugin::claims(read),
        Outcome::PluginConformance(read) => plugin::conformance::judged(read),
        Outcome::PluginProvenance(read) => plugin::provenance(read),
        Outcome::PluginRecording(read) => plugin::recording::said(read),
        Outcome::Provenance(report) => provenance::comes_from(report),
        Outcome::Catalogue(report) => catalogue::holds(report),
        Outcome::Wiring(_) | Outcome::Substitution(_) => wiring::shown(outcome),
        Outcome::Settings(report) => stores::settings(report),
        Outcome::Credentials(inventory) => credentials::listing(inventory),
        Outcome::Stored(report) => stored::kept(report),
        Outcome::SelfUpdate(report) => self_update::standing(report),
        Outcome::Space(report) => space::reckoning(report),
        Outcome::StopSeeding(offer) => space::letting(offer),
        Outcome::Bandwidth(_) | Outcome::Upkeep(_) => bandwidth::shown(outcome),
        Outcome::Pausing(report) => bandwidth::pausing(report),
        Outcome::Lifecycle(report) => stack::lifecycle(report),
        Outcome::Status(report) => stack::status(report),
        Outcome::Doctor(report) => doctor::diagnosis(report),
        Outcome::Repair(_) | Outcome::Undo(_) => repair::repaired(outcome),
        Outcome::Seed(report) => seed::seeding(report),
        Outcome::Reset(report) => stack::reset(report),
        Outcome::Uninstall(report) => uninstall::removal(report),
        Outcome::Wizard(report) => standing(report),
        Outcome::Update(report) => update::update(report),
        Outcome::Backup(_) | Outcome::Bundle(_) | Outcome::Archives(_) => archive::shown(outcome),
        Outcome::Restore(_) | Outcome::Copying(_) => copying::copied(outcome),
        Outcome::Watch(report) => stack::watch(report),
        Outcome::Walkthrough(report) => walkthrough::ending(report),
    }
}

/// Where setup stands, for somebody who asked rather than answered.
///
/// The plan is shown only once every question has an answer, because until then
/// it is a partial list of settings that reads as the whole of what will be
/// written. Its values arrive withheld where they are credentials, and are put
/// through unexamined here — deciding again which of them to hide would be a
/// second rule to keep in step with the one that already did it.
fn standing(report: &WizardReport) -> Lines {
    let mut lines = Lines::default();
    if !report.offered {
        lines.put(format!("{PRODUCT} is already set up on this machine."));
        return lines;
    }
    if report.phase == Phase::Applying {
        lines.put("An earlier apply stopped part-way and has not been recovered.".to_owned());
        for change in &report.written {
            lines.put(format!("  · it had written: {change}"));
        }
    }
    lines.put(format!("Setup is at: {}", report.at.label()));
    for step in &report.unanswered {
        lines.put(format!("  · still to answer: {}", step.label()));
    }
    if report.ready_for_review {
        lines.put("Every question is answered.".to_owned());
        lines.put(String::new());
        lines.put("What applying will write:".to_owned());
        for setting in &report.plan {
            lines.put(format!("  {}={}", setting.key, setting.value));
        }
    }
    lines
}

/// The same answer, for something that will parse it.
fn machine_readable(outcome: &Outcome) -> Lines {
    let mut lines = Lines::for_a_parser();
    lines.put(
        outcome
            .clone()
            .envelope()
            .to_json()
            .unwrap_or(UNRENDERABLE.to_owned()),
    );
    lines
}

/// What versions are in play, and what the one this build is brought.
///
/// The numbers first and in five lines, because somebody checking which version
/// they are on wants that answer and not a paragraph before it. What changed goes
/// underneath, where it is the second half of the same question rather than a
/// separate command somebody has to know exists.
fn versions(report: &VersionReport) -> Lines {
    let mut lines = Lines::default();
    lines.put(format!("{PRODUCT} {}", report.binary));
    lines.put(format!("stack {}", report.stack));
    lines.put(format!("manifest schema {:?}", report.supported_schema));
    match &report.compose {
        Some(version) => lines.put(format!("compose {version}")),
        None => lines.put("compose not reachable"),
    }
    match report.attestation_status {
        Some(taken) => lines.put(format!("attestation status list taken {}", taken.said())),
        None => lines.put("attestation status list unreadable: no Android device key registers"),
    }
    lines.extend(changelog::notes(&report.changelog, &report.binary));
    lines
}

/// The forms this stack declares, in its own words.
///
/// The id first, because that is what gets typed, and the description after it, because
/// that is what decides which one to type. A form that cannot be combined says so here
/// rather than only when a combination is refused: somebody choosing between two forms is
/// exactly who needs to know it is a choice.
fn forms(report: &FormsReport) -> Lines {
    let mut lines = Lines::default();
    // Said rather than shown as nothing. A stack is free to declare no forms, and a
    // command that answered that with a blank screen would read as a broken command
    // rather than as an answer.
    if report.forms.is_empty() {
        lines.put("This stack declares no forms.");
        return lines;
    }
    for form in &report.forms {
        lines.put(format!("{} — {}", form.id, form.description));
        if !form.composable {
            lines.put("    on its own; it cannot be combined with another form");
        }
    }
    lines
}

/// One log line, as it should reach a terminal.
pub(crate) fn logged(service: &str, line: &str) -> String {
    format!(
        "{:<12} {}",
        lemonfiber_words::text::plain(service),
        lemonfiber_words::text::plain(line)
    )
}

#[cfg(test)]
pub(crate) mod tests;
