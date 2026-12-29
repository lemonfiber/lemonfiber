//! Every question the dashboard can be asked, in the order the list reads them.

use lemonfiber_api::read::table::{
    ALERTS, AUTOMATIONS, BANDWIDTH, BOOT, CATALOGUE, CHECKS, CLIENTS, CONFIG, COPYING, CREDENTIALS,
    FORMS, FRONT_DOOR, HELD, HISTORY, HOSTING, MIGRATION, NEWS, OUTBOUND, PLAYING, PROVENANCE,
    QUALITY, QUEUE, REQUESTS, SETTLED, STACK, STORED, STUCK, SUBTITLES, TRACE, UNINSTALL, UPDATE,
    VERSION, WATCHER,
};

use super::{Narrows, Needed, Question, Wants};

/// The question the list opens on.
///
/// Held apart from the rest for the reason the selected choice is: a list built
/// from a slice that might have been empty carries a case for there being no
/// questions, which is not a state this screen can be in.
pub(super) static OPENS_ON: Question = Question {
    name: "versions",
    about: "this program, the stack it operates, and the container engine",
    read: VERSION,
    needs: Needed::Nothing,
};

/// The questions after it, read from what the stack is towards what it is doing
/// for the people who asked.
///
/// Each narrowing sits under the listing it narrows. The pair is two entries rather
/// than one that takes an optional word, because for five of these reads naming
/// nothing is already a request in its own right — every setting, the whole
/// household, every form, the whole diagnosis — so a line where nothing typed meant
/// the listing would leave no way to refuse an empty one, and an empty one is exactly
/// what somebody who meant to name something has given.
///
/// A trace is the one narrowing whose listing is not a listing. Following a show
/// already answers season by season, so what the narrowing sits under is a report
/// rather than a list — and the season is typed for that very reason: the list it
/// would be picked off is the answer somebody narrowing is trying not to ask for.
pub(super) static AFTER: &[Question] = &[
    Question {
        name: "how this stack is doing",
        about: "every check that disturbs nothing, and what each one found",
        read: CHECKS,
        needs: Needed::Nothing,
    },
    Question {
        name: "one family of checks",
        about: "narrow that to one family, or to one check by the name its finding gives it",
        read: CHECKS,
        needs: Needed::Typed(&[Wants {
            asks: "Which checks, by the family or by the name a finding gives one",
            narrows: Narrows::Family,
        }]),
    },
    Question {
        name: "forms",
        about: "the forms this stack declares, and what each one is for",
        read: FORMS,
        needs: Needed::Nothing,
    },
    Question {
        name: "what starting one would come to",
        about: "take one of the forms and say what starting it would do",
        read: FORMS,
        needs: Needed::Picked {
            at: FORMS,
            narrows: Narrows::Form,
        },
    },
    Question {
        name: "configuration",
        about: "every configuration key, with credentials withheld",
        read: CONFIG,
        needs: Needed::Nothing,
    },
    Question {
        name: "one configuration key",
        about: "read one configuration key by name, withheld where the listing withholds it",
        read: CONFIG,
        needs: Needed::Typed(&[Wants {
            asks: "Which configuration key, by the name it goes by",
            narrows: Narrows::Setting,
        }]),
    },
    Question {
        name: "quality",
        about: "the quality in force, what it means, and what it costs",
        read: QUALITY,
        needs: Needed::Nothing,
    },
    Question {
        name: "what was asked for",
        about: "what the household asked for, and where each request stands",
        read: REQUESTS,
        needs: Needed::Nothing,
    },
    Question {
        name: "what one person asked for",
        about: "narrow that to one member of the household",
        read: REQUESTS,
        needs: Needed::Typed(&[Wants {
            asks: "Which member, as you would say their name",
            narrows: Narrows::Member,
        }]),
    },
    Question {
        name: "what one person can watch",
        about: "what is already on the shelf for one member, as their own account sees it",
        read: HELD,
        needs: Needed::Typed(&[Wants {
            asks: "Whose shelf, as you would say their name",
            narrows: Narrows::Member,
        }]),
    },
    Question {
        name: "what is playing",
        about: "who is watching what right now, and on which device",
        read: PLAYING,
        needs: Needed::Nothing,
    },
    Question {
        name: "what one person is playing",
        about: "narrow that to one member of the household",
        read: PLAYING,
        needs: Needed::Typed(&[Wants {
            asks: "Which member, as you would say their name",
            narrows: Narrows::Member,
        }]),
    },
    Question {
        name: "what keeps running without you",
        about: "which long commands this machine keeps going, and whether it says it is",
        read: HOSTING,
        needs: Needed::Nothing,
    },
    Question {
        name: "where the household begins",
        about: "the one address to send somebody who lives here, and why nothing else is",
        read: FRONT_DOOR,
        needs: Needed::Nothing,
    },
    Question {
        name: "how the stack runs without lemonfiber",
        about: "which stack this is, where its project is, and the plain Compose words that \
                start it",
        read: STACK,
        needs: Needed::Nothing,
    },
    Question {
        name: "what setup settled",
        about: "the data root, the ways of downloading and the user the services run as, and \
                whether this stack is set up",
        read: SETTLED,
        needs: Needed::Nothing,
    },
    Question {
        name: "what is new",
        about: "lemonfiber's releases, what the household has asked for, and what is wrong, \
                each newest first",
        read: NEWS,
        needs: Needed::Nothing,
    },
    Question {
        name: "what is kept on this machine",
        about: "every file lemonfiber writes, where it is, and why it is kept",
        read: STORED,
        needs: Needed::Nothing,
    },
    Question {
        name: "what you are told about",
        about: "the preset in force, what it means, and any event set apart from it",
        read: ALERTS,
        needs: Needed::Nothing,
    },
    Question {
        name: "what is already on this machine",
        about:
            "the stacks already standing here, the ports they hold, and what could not be taken \
                over",
        read: MIGRATION,
        needs: Needed::Nothing,
    },
    Question {
        name: "what has already been changed",
        about: "every change lemonfiber made, what it did, and how far each could be put back",
        read: HISTORY,
        needs: Needed::Nothing,
    },
    Question {
        name: "which credentials are held",
        about: "every secret in the stack, what uses it, and where it stands — never its value",
        read: CREDENTIALS,
        needs: Needed::Nothing,
    },
    Question {
        name: "how the line is shared",
        about:
            "what the line carries, what the stack takes of it, and whether the clients keep to it",
        read: BANDWIDTH,
        needs: Needed::Nothing,
    },
    Question {
        name: "what to watch on",
        about: "which app to use on each kind of device, and where to use something else",
        read: CLIENTS,
        needs: Needed::Nothing,
    },
    Question {
        name: "where this copy of lemonfiber stands",
        about: "whether anything newer has been released, and the exact command for whatever \
                put this copy here",
        read: UPDATE,
        needs: Needed::Fixed(Narrows::Object, "self"),
    },
    Question {
        name: "what the stack would move to",
        about: "which services have a newer version pinned, how large each step is, and which \
                of them cannot be walked back",
        read: UPDATE,
        needs: Needed::Fixed(Narrows::Object, "stack"),
    },
    Question {
        name: "what leaves this machine",
        about: "every request lemonfiber makes, what it sends, and how to stop each one",
        read: OUTBOUND,
        needs: Needed::Nothing,
    },
    Question {
        name: "what each service is for",
        about: "what every service does for you in plain language, what you lose while it \
                is down, and anything this stack has dropped",
        read: CATALOGUE,
        needs: Needed::Nothing,
    },
    Question {
        name: "where each service comes from",
        about: "the licence every service is published under, the project behind it, and the \
                exact image this stack pins",
        read: PROVENANCE,
        needs: Needed::Nothing,
    },
    Question {
        name: "what is stuck",
        about: "the downloads that have stopped, each one followable",
        read: STUCK,
        needs: Needed::Picked {
            at: TRACE,
            narrows: Narrows::Term,
        },
    },
    Question {
        name: "where one thing is",
        about: "follow one show or film across the services",
        read: TRACE,
        needs: Needed::Typed(&[Wants {
            asks: "What to follow",
            narrows: Narrows::Term,
        }]),
    },
    Question {
        name: "where one season of it is",
        about: "narrow that to one season, instead of every season of the show",
        read: TRACE,
        needs: Needed::Typed(&[
            Wants {
                asks: "What to follow",
                narrows: Narrows::Term,
            },
            Wants {
                asks: "Which season, as a number",
                narrows: Narrows::Season,
            },
        ]),
    },
    // Last, and deliberately: it is the one question here whose answer an operator
    // reads before deciding to stop using this at all, and a list is read from what
    // the stack is towards what becomes of it.
    Question {
        name: "what removing lemonfiber would take",
        about: "every container, image and path one of the four removals would take, and \
                what each occupies",
        read: UNINSTALL,
        needs: Needed::Typed(&[Wants {
            asks: "which removal — stop, services, configuration or media",
            narrows: Narrows::Removal,
        }]),
    },
    Question {
        name: "what the outside watcher sees",
        about: "whether the monitor outside the stack answers, what each of its monitors sees \
                beside what it covers, and what nothing watches",
        read: WATCHER,
        needs: Needed::Nothing,
    },
    Question {
        name: "what the automations are doing",
        about: "each automation the stack runs beside its services, whether it is proved to \
                work against real data, what it was proved against and why it is not working",
        read: AUTOMATIONS,
        needs: Needed::Nothing,
    },
    Question {
        name: "where the subtitles stand",
        about: "whether the subtitle finder is set up and proved, the language profile, each \
                provider and whether it is in use, and each item still missing a wanted language",
        read: SUBTITLES,
        needs: Needed::Nothing,
    },
    Question {
        name: "what copy is running",
        about: "the backup or restore running on this machine now, how far it has got, the part \
                it is writing, and whether it is slowed on purpose or stalled",
        read: COPYING,
        needs: Needed::Nothing,
    },
    Question {
        name: "what is wedged in the queue",
        about: "every download that is stalled, slow, failed or orphaned, why, its strikes, \
                and what the newest healing runs did",
        read: QUEUE,
        needs: Needed::Nothing,
    },
    Question {
        name: "what the last restart left",
        about: "when this machine last started, and whether the stack, its tunnel and its \
                forwarded port came back after it",
        read: BOOT,
        needs: Needed::Nothing,
    },
];
