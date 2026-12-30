//! What can be made again: the stack as written, the services' own configuration, and
//! what is copied or kept for a browser.

use crate::config::paths::Paths;

use super::super::Entry;

pub(super) const REMADE: &[Entry] = &[
    Entry {
        accessor: "stack",
        what: "the materialised stack",
        why: "The project Compose is pointed at and every service's starting files, written \
              out of the stack description this build carries. Any run that starts something \
              writes them again.",
        secret: false,
        at: Paths::stack,
    },
    Entry {
        accessor: "service_config",
        what: "each service's own configuration",
        why: "The directories the containers mount and write their own settings, databases and \
              API keys into. What is in them is theirs rather than lemonfiber's, and this is the \
              largest thing here by far.",
        secret: true,
        at: Paths::service_config,
    },
    Entry {
        accessor: "backups",
        what: "the backup archives",
        why: "Each one a copy of the configuration above, so an archive holds whatever that held \
              — the credentials included. Nothing sends one anywhere.",
        secret: true,
        at: Paths::backups,
    },
    Entry {
        accessor: "copying",
        what: "the reading of the backup or restore running now",
        why: "How far the copy running on this machine has got, and the lock it holds while it \
              runs, so any process can say so whoever started it. It names what is copied and \
              never what the files hold, and the reading goes when the copy ends.",
        secret: false,
        at: Paths::copying,
    },
    Entry {
        accessor: "restoring",
        what: "the record of the restore running now",
        why: "How far putting a backup back has got, so the next command finishes it or takes it \
              back where it was cut off. It names each directory it replaces and each key that \
              stops working with it, by its digest and never its secret, and goes when the \
              restore ends. Removing it before then leaves a restore that was cut off half done.",
        secret: true,
        at: Paths::restoring,
    },
    Entry {
        accessor: "awaited",
        what: "what the last restores put back that has not been healthy since",
        why:
            "Each service by name, with the backup made before it was replaced, so that backup is \
              kept until what was restored works. It goes once everything has been healthy. \
              Removing it before then lets that backup be pruned like any other.",
        secret: false,
        at: Paths::awaited,
    },
    Entry {
        accessor: "earlier",
        what: "the version of each plugin its last update replaced",
        why: "What undoing that update puts back: its record, what it shipped, and a copy of the \
              data of each service the update moved to another image, which holds whatever that \
              service kept, credentials included. LEMONFIBER_PLUGIN_UNDO_DAYS says how long it \
              is kept. Removing it leaves those updates with nothing to go back to.",
        secret: true,
        at: Paths::earlier,
    },
    Entry {
        accessor: "bundles",
        what: "the support bundles kept for a browser",
        why: "A bundle asked for from the web surface is written here so it can be handed back \
              to the browser that asked for it. Every value in one is replaced by a stand-in \
              before it is written, and nothing sends one anywhere either.",
        secret: false,
        at: Paths::bundles,
    },
    Entry {
        accessor: "exports",
        what: "the log lines exported from the web surface",
        why: "An export of the services' log lines asked for from the web surface is written \
              here, one text file each, so the operator can open it. Every value in one is \
              replaced by a stand-in before it is written, and nothing sends one anywhere \
              either.",
        secret: false,
        at: Paths::exports,
    },
    Entry {
        accessor: "hosted",
        what: "what a command this machine keeps running has said",
        why: "A command handed to this machine's service manager has no terminal to speak in, so \
              what it would have said goes here instead — one file per command, appended to. It \
              is the only record of what a guard or a clock did while nobody was watching. \
              Removing it loses that history and stops nothing.",
        secret: false,
        at: Paths::hosted,
    },
    Entry {
        accessor: "storage_state",
        what: "what the disk could do last time",
        why: "Whether importing by hardlink worked when it was last looked at, so losing that \
              capability is noticed rather than showing up as a disk filling twice as fast. \
              Losing this costs one run's history and nothing else.",
        secret: false,
        at: Paths::storage_state,
    },
];
