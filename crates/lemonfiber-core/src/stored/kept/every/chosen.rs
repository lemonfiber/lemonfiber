//! What the operator answered and chose, and what lemonfiber keeps of the stack and the
//! machine it runs on for them.

use crate::config::paths::Paths;

use super::super::Entry;

pub(super) const CHOSEN: &[Entry] = &[
    Entry {
        accessor: "env_file",
        what: "the settings file",
        why: "Every answer setup collected, and everything the stack is run with. It is handed \
              to Compose as it stands, and it is the one file to keep if you keep one.",
        secret: true,
        at: Paths::env_file,
    },
    Entry {
        accessor: "settings",
        what: "the settings you recorded for plugins",
        why: "Each value you chose for a setting a plugin's service reads, by its name. A \
              setting you never recorded is not here, and its service is written with the \
              plugin's default.",
        secret: false,
        at: Paths::settings,
    },
    Entry {
        accessor: "secrets",
        what: "the secrets lemonfiber holds",
        why: "Every credential lemonfiber holds, its own included: each value a plugin's \
              recipe captured, lemonfiber minted or you entered, by its name, with the one \
              earlier value of each that undoing a change puts back, and the key the change \
              journal's fingerprints of them are taken under. It is never written into the \
              stack, and nothing records it anywhere else.",
        secret: true,
        at: Paths::secrets,
    },
    Entry {
        accessor: "secrets_files",
        what: "each service's own secrets file",
        why: "One file per service that names a secret, written from the secrets above and \
              handed to Compose for that service alone. Any run that writes the service's \
              entry writes its file again.",
        secret: true,
        at: Paths::secrets_files,
    },
    Entry {
        accessor: "setup_progress",
        what: "setup's saved progress",
        why: "What you had answered when you last stopped part-way through setup, so leaving \
              resumes rather than restarts. It carries the credentials you had entered by then, \
              and it is deleted the moment setup finishes.",
        secret: true,
        at: Paths::setup_progress,
    },
    Entry {
        accessor: "admission",
        what: "the web interface's password",
        why: "What proves the password you set for the web interface, kept as an Argon2id \
              verifier and never as the password itself — there is no key that would turn it \
              back. It is what lets the surface be offered to your network at all, and \
              removing it takes that offer away.",
        secret: true,
        at: Paths::admission,
    },
    Entry {
        accessor: "companion",
        what: "what pairing a phone rests on",
        why: "The certificate the web interface presents when it is served encrypted, and its \
              key; this stack's own identifier, which a paired phone knows it by; and the port \
              it was last served on. Removing it means every paired phone refuses this machine \
              until it is paired again.",
        secret: true,
        at: Paths::companion,
    },
    Entry {
        accessor: "outbound",
        what: "the record of what left this machine",
        why: "When each outbound request went, what kind it was, and where it went — so what \
              the enumeration says would be sent can be checked against what was. It carries no \
              header, no body and no query, which is the whole of why it is safe to keep.",
        secret: false,
        at: Paths::outbound,
    },
    Entry {
        accessor: "updates",
        what: "what the release list last said",
        why: "When lemonfiber last asked which version of itself is newest, what the answer \
              was, and how many of those asks went unanswered — which is what keeps a machine \
              with no route out from reaching for the network on every run. Nothing about you \
              and nothing about this machine ever goes the other way.",
        secret: false,
        at: Paths::updates,
    },
    Entry {
        accessor: "bandwidth",
        what: "what the line was declared to carry",
        why: "The share of the connection the stack was told to keep to, the hours it keeps \
              them, and what the line has been seen to carry. Nothing about what was moved \
              over it — only how much, and when.",
        secret: false,
        at: Paths::bandwidth,
    },
    Entry {
        accessor: "journal",
        what: "the change journal",
        why: "What the last run wrote, so a repair can be put back. The fields that changed and \
              what they were — nothing about you and nothing about what you watch. A change to \
              a credential is recorded by the fingerprints of its values, never by a value.",
        secret: false,
        at: Paths::journal,
    },
    Entry {
        accessor: "journal_key",
        what: "the change journal's key",
        why: "What a change journal an earlier release wrote sealed its credentials with. It is \
              read only to open them, so they are recorded by their fingerprints, and it is \
              taken away the next time the journal is written.",
        secret: true,
        at: Paths::journal_key,
    },
    Entry {
        accessor: "baseline",
        what: "the expected-state baseline",
        why: "What lemonfiber last wrote into each service, which is the only way a later run \
              can tell a value you changed from one it set itself and would otherwise write \
              over.",
        secret: false,
        at: Paths::baseline,
    },
    Entry {
        accessor: "materialised",
        what: "the record of what was written to the stack directory",
        why: "A checksum for each compose file lemonfiber wrote, so a file you edited by hand is \
              recognised as yours rather than replaced on the next run.",
        secret: false,
        at: Paths::materialised,
    },
    Entry {
        accessor: "quality",
        what: "the quality choice",
        why: "Which preset is in force, for everything and per media type, so a later run \
              applies the choice you made rather than the default.",
        secret: false,
        at: Paths::quality,
    },
    Entry {
        accessor: "quality_sync",
        what: "when each curator's quality profiles were last written and read back",
        why: "So a sync that has not run yet is told from one that failed, and a curator \
              something else writes from one that drifted.",
        secret: false,
        at: Paths::quality_sync,
    },
    Entry {
        accessor: "subtitles",
        what: "which subtitle providers are left out, what the watched libraries held, and \
               the last test fetch",
        why: "Each provider a subtitle finder is left without, because it refused the \
              credential the finder holds for it or turned the finder away for asking too \
              often, and until when, so a later run does not hand the finder a provider that \
              stopped answering it; each item the watched curators' libraries held, so the \
              subtitles of one removed are removed only once it has stayed gone; and what the \
              last test fetch came to, so a read shows the proof without fetching again.",
        secret: false,
        at: Paths::subtitles,
    },
    Entry {
        accessor: "subtitles_fetch",
        what: "whether a subtitle fetch is running",
        why: "Held while lemonfiber fetches subtitles, so a second fetch does not run beside it \
              and a read can say one is running.",
        secret: false,
        at: Paths::subtitles_fetch,
    },
    Entry {
        accessor: "cross_seed",
        what: "whether the torrent client turned the cross-seed tool's credential away, and \
               the last proof",
        why: "Since the proof last saw the torrent client take the cross-seed tool's \
              credential, whether the client refused it, so additions stay halted until it is \
              taken again; and what the last proof came to, so a read shows it without proving \
              again.",
        secret: false,
        at: Paths::cross_seed,
    },
    Entry {
        accessor: "announce",
        what: "when each announce filter was loaded, and the last proof",
        why: "When each of the announce watcher's filters was loaded, so a filter that has \
              matched nothing since is told apart from one loaded a moment ago; and what the \
              last proof came to, so a read shows it without proving again.",
        secret: false,
        at: Paths::announce,
    },
    Entry {
        accessor: "announce_filters",
        what: "the announce filters you made",
        why: "Each filter you made for the announce watcher, whole, with its limit: what the \
              watcher is handed, and what a change in its own screen is put back to.",
        secret: false,
        at: Paths::announce_filters,
    },
    Entry {
        accessor: "notifications",
        what: "the notification choice",
        why: "How much you asked to be told about, and the individual events you set apart from \
              that answer.",
        secret: false,
        at: Paths::notifications,
    },
    Entry {
        accessor: "autostart",
        what: "your answer about starting on boot",
        why: "Whether you asked for the stack to come back after this machine restarts, which \
              form that means, and whether the last thing you asked for was a stop. It is the \
              answer you gave and not a claim that it works — on a Mac or a Windows machine, \
              half of what makes it work is a Docker Desktop setting lemonfiber cannot write.",
        secret: false,
        at: Paths::autostart,
    },
    Entry {
        accessor: "boot",
        what: "which restart of this machine was last acted on",
        why: "So a run can tell a machine that has just restarted from one that has not, and \
              report a boot that failed once rather than every time you type something. It is \
              what this machine did, kept apart from what you asked for.",
        secret: false,
        at: Paths::boot,
    },
    Entry {
        accessor: "scheduled",
        what: "what each service run on a schedule last did",
        why: "When each run-and-exit service last ran, how it ended and the lines a failed run \
              wrote, its credentials withheld, so a missed time is made up once and a failed \
              run is reported until one ends well.",
        secret: false,
        at: Paths::scheduled,
    },
    Entry {
        accessor: "run_locks",
        what: "which services run on a schedule are kept from running",
        why: "Held while such a service runs, so it never runs twice at once, and while its files \
              are copied or replaced, so no run writes them meanwhile. Each says which operation \
              holds it. A backup leaves them out.",
        secret: false,
        at: Paths::run_locks,
    },
    Entry {
        accessor: "wakes",
        what: "when each job this machine keeps running last did its work",
        why: "When each hosted job started, when it last completed a wake, and why the last \
              one that came to nothing did, in words of lemonfiber's own. It is how the \
              checks tell a job that hangs from one that is only waiting for its next wake.",
        secret: false,
        at: Paths::wakes,
    },
    Entry {
        accessor: "watcher",
        what: "the monitors lemonfiber made in the outside watcher",
        why: "The id the watcher answered for each monitor lemonfiber provisioned, what each \
              was asked to watch and what it watches instead where it could not. It is the \
              only way a monitor is paired with the service, entry point or job it covers: \
              never by its name or its address, which you may change in the watcher itself.",
        secret: false,
        at: Paths::watcher,
    },
];
