//! The household's own records, the plugins and keys let in, and what lemonfiber did on its
//! own and has to answer for.

use crate::config::paths::Paths;

use super::super::Entry;

pub(super) const RECORDED: &[Entry] = &[
    Entry {
        accessor: "accepted",
        what: "the questions you have already settled",
        why: "The choices whose cost was stated to you once — running with no VPN, or with a \
              provider that forwards no port — so they are not put to you again every run.",
        secret: false,
        at: Paths::accepted,
    },
    Entry {
        accessor: "refusals",
        what: "why you turned a request down",
        why: "The request service has nowhere to keep a reason, so a refusal it sends carries \
              none. This is lemonfiber's own note of what you said, so the person who asked can \
              still be told why.",
        secret: false,
        at: Paths::refusals,
    },
    Entry {
        accessor: "asks",
        what: "what each person asked for of music and books",
        why: "No request service holds an ask for music or books, so lemonfiber keeps each one \
              itself: what was asked, by whom, and whether you let it through or turned it down.",
        secret: false,
        at: Paths::asks,
    },
    Entry {
        accessor: "asked_as_owner",
        what: "which member each request asked as the request service's owner was for",
        why: "Where members ask as the request service's owner, the request service records \
              each of those requests as the owner's, so lemonfiber keeps whose each one is: it \
              counts toward that member's allowance and is listed as theirs.",
        secret: false,
        at: Paths::asked_as_owner,
    },
    Entry {
        accessor: "cover_hosts",
        what: "where music and book covers were fetched from",
        why: "A cover is fetched from wherever the curator says it is, so lemonfiber notes \
              each host it fetched one from, and the account of what leaves this machine names \
              them.",
        secret: false,
        at: Paths::cover_hosts,
    },
    Entry {
        accessor: "asking_faults",
        what: "why a member's search or ask was last not working",
        why: "A member is told only that asking isn't working right now, so lemonfiber keeps \
              the code of each cause, how many times and when last, and lemonfiber doctor names \
              them; nothing else about the failure is kept.",
        secret: false,
        at: Paths::asking_faults,
    },
    Entry {
        accessor: "notify_backends",
        what: "where alerts are delivered",
        why: "Each notification back-end you added, who chose it, how far it is proven and what \
              became of its deliveries, so a message that never arrived is told apart from one \
              that was never sent.",
        secret: false,
        at: Paths::notify_backends,
    },
    Entry {
        accessor: "notify_secrets",
        what: "what each notification back-end is reached with",
        why: "The token each back-end takes messages with, kept apart from the list of back-ends \
              so nothing that shows you where alerts go ever reads one.",
        secret: true,
        at: Paths::notify_secrets,
    },
    Entry {
        accessor: "notify_events",
        what: "what each service tells the core what happened with",
        why: "The digest of the key each curator and the media server send what happened with, \
              so an event is taken only from the service the key was handed to and the key \
              itself is kept nowhere but there.",
        secret: false,
        at: Paths::notify_events,
    },
    Entry {
        accessor: "handoffs",
        what: "when each person was handed a code",
        why: "The media server says which devices are signed in and nothing about a code \
              handed over and not yet used. This is what tells somebody still to sign in \
              from somebody never handed anything.",
        secret: false,
        at: Paths::handoffs,
    },
    Entry {
        accessor: "gate_read",
        what: "where the request gate's record was last read",
        why: "The doctor reports what the request gate refused and removed since it last \
              looked. This is the place it reached, so each refusal and removal is reported \
              once.",
        secret: false,
        at: Paths::gate_read,
    },
    Entry {
        accessor: "plugins",
        what: "what is installed of somebody else's",
        why: "Each plugin you installed, and what installing it settled: the images it runs, \
              the digest that fixes each one, the tier each is published on and where inside \
              its container it keeps its own state. It is the only record that a stranger's \
              service is on this machine, so losing it does not leave you with no plugins — it \
              leaves you with plugins nothing can account for.",
        secret: false,
        at: Paths::plugins,
    },
    Entry {
        accessor: "nonconforming",
        what: "what a plugin answered outside its contract",
        why: "Each answer an installed plugin's adapter gave that its contract does not \
              allow. The plugin fills none of that capability until a proof it passes clears \
              it, so losing this would let it fill one again unproven.",
        secret: false,
        at: Paths::nonconforming,
    },
    Entry {
        accessor: "plugin_starting",
        what: "what each installed plugin is run with again",
        why: "Each installed plugin's manifest and the starting files its run proofs use, \
              kept once the install holds so the doctor and its demand recipes work after \
              its source is gone. Removing a plugin takes its directory away.",
        secret: false,
        at: Paths::plugin_starting,
    },
    Entry {
        accessor: "run_verdicts",
        what: "what each plugin's run proofs last came to",
        why: "Each run proof's last verdict, against the image, the arguments and the \
              starting files it ran with, so the doctor runs it again only when one of those \
              moves rather than on every diagnosis.",
        secret: false,
        at: Paths::run_verdicts,
    },
    Entry {
        accessor: "catalogue",
        what: "the newest plugin catalogue this machine verified",
        why: "Which release of the signed plugin catalogue was the newest one checked here. \
              An older release is still validly signed, and this is what refuses one that \
              was replaced.",
        secret: false,
        at: Paths::catalogue,
    },
    Entry {
        accessor: "keys",
        what: "the keys other programs reach the web interface with",
        why: "Each key's name, scope and the SHA-256 digest of its secret, never the secret \
              itself. Removing an entry revokes that key, and removing the file revokes \
              every one.",
        secret: true,
        at: Paths::keys,
    },
    Entry {
        accessor: "keys_used",
        what: "when each key was last used",
        why: "When each key last reached the web interface, kept apart from the keys so \
              writing it never rewrites them. It holds no part of any secret.",
        secret: false,
        at: Paths::keys_used,
    },
    Entry {
        accessor: "device_keys",
        what: "the phones that may prove they are you",
        why: "The public half of each key a phone registered to stand in for your password \
              when a key is minted, with what attested where it lives. Nothing here could \
              sign anything.",
        secret: false,
        at: Paths::device_keys,
    },
    Entry {
        accessor: "device_key_metadata",
        what: "the authenticator metadata you imported",
        why: "The file the FIDO Alliance's Metadata Service publishes, as you downloaded it: \
              which security keys and platform authenticators there are, where each keeps \
              its keys, and the roots that vouch for them. A browser's key is read against \
              it, and nothing is fetched to refresh it.",
        secret: false,
        at: Paths::device_key_metadata,
    },
    Entry {
        accessor: "push_endpoints",
        what: "the phones that asked to be woken",
        why: "The address each phone's distributor gave, the keys a message is encrypted to, \
              and how many it is owed. Without it no phone hears of an alert until it is \
              opened.",
        secret: true,
        at: Paths::push_endpoints,
    },
    Entry {
        accessor: "invitations",
        what: "when each invitation was offered",
        why: "When each account nobody has claimed yet was offered. Only an account named \
              here is an invitation that runs out and is taken back.",
        secret: false,
        at: Paths::invitations,
    },
    Entry {
        accessor: "accesses",
        what: "how each account of the household is got in to",
        why: "By account, its name, when its password was last chosen and by which way, when a \
              one-time code opened it, when it was last reset, and what the doctor's last try \
              without a password came to. No password and no code is in it.",
        secret: false,
        at: Paths::accesses,
    },
    Entry {
        accessor: "playback",
        what: "the household's viewing history",
        why: "What was played on the media server, a file a day: each play under the member \
              whose account it played under, unless members' history is off, and each day's \
              totals, which name nobody. It goes once it is older than the days playback \
              statistics are kept, and the recorder hands none of it to any service.",
        secret: false,
        at: Paths::playback,
    },
    Entry {
        accessor: "cleanup",
        what: "the library cleanup plans drawn and what was removed",
        why: "The ids of the cleanup plans drawn and not yet applied, so a confirmation \
              covers one plan once, the plan drawn last, what the last apply removed, kept \
              or found already gone, and the last proof. It names no member.",
        secret: false,
        at: Paths::cleanup,
    },
    Entry {
        accessor: "metrics",
        what: "the stack's metrics",
        why: "What each exporter the stack declares answered, a directory a target holding a \
              file a day, why each target's last scrape failed, which declared series each \
              exporter types as counters and the labels that tell the lines of each apart, the \
              digest of each dashboard as it was last written, \
              and the last proof. A day's file goes once it \
              is older than the days metrics are kept, and the scraper hands none of it to any \
              service.",
        secret: false,
        at: Paths::metrics,
    },
    Entry {
        accessor: "metrics_dashboards",
        what: "the dashboards generated from the stack",
        why: "A file a dashboard, generated from what the stack's services declare, so the web \
              interface and a renderer draw the same dashboards and a hand edit is told apart.",
        secret: false,
        at: Paths::metrics_dashboards,
    },
    Entry {
        accessor: "metrics_renderer",
        what: "what the metrics renderer reads the metrics with",
        why: "The digest of the renderer's key, so a query of the metrics is answered only to \
              the renderer without the key itself being kept.",
        secret: false,
        at: Paths::metrics_renderer,
    },
    Entry {
        accessor: "stack_listener",
        what: "where the stack's services reach the core",
        why: "The port drawn for them, which stays the same from run to run, the address the \
              container engine gives this machine, which command last served them there, and \
              why none does where one could not.",
        secret: false,
        at: Paths::stack_listener,
    },
    Entry {
        accessor: "expiring",
        what: "how long a request may wait for a decision",
        why: "What the household agreed about requests nobody rules on: how long one waits \
              before it is closed. Without it nothing is closed, because nobody agreed to \
              it.",
        secret: false,
        at: Paths::expiring,
    },
    Entry {
        accessor: "held_back",
        what: "whose asking was taken away while the disk was full",
        why: "Each member whose permission to ask was taken away while the disk had no room, \
              and what came off them, so exactly that is given back once there is room \
              again.",
        secret: false,
        at: Paths::held_back,
    },
    Entry {
        accessor: "forwarded",
        what: "the port the egress guard last forwarded",
        why: "The port the VPN's egress guard last forwarded, which every torrent client was \
              set to take, so a client is set again only when the guard's answer changes.",
        secret: false,
        at: Paths::forwarded,
    },
    Entry {
        accessor: "healing",
        what: "how the queue has been healed",
        why: "Each unhealthy download's strikes, so one is acted on only after enough looks \
              in a row find it wedged for the same reason; what the latest look found; and \
              the newest runs, each with what was dropped, blocklisted and searched for \
              again, and why.",
        secret: false,
        at: Paths::healing,
    },
    Entry {
        accessor: "outbox",
        what: "what you have been told, and what is still owed you",
        why: "Every alert decided and not yet delivered, and what was already said, so an \
              alert held while a channel was down is delivered once it is back rather than \
              lost.",
        secret: false,
        at: Paths::outbox,
    },
    Entry {
        accessor: "conditions",
        what: "what is wrong, and since when",
        why: "Each condition the doctor found, since when it has held and whether you were \
              told, so how long something has been broken and whether it comes and goes are \
              answered across runs.",
        secret: false,
        at: Paths::conditions,
    },
    Entry {
        accessor: "halted",
        what: "which containers lemonfiber stopped itself",
        why: "Each container lemonfiber stopped, so one that exits with an error when told \
              to stop reads as stopped rather than as a fault. Starting it again lets go of \
              it.",
        secret: false,
        at: Paths::halted,
    },
    Entry {
        accessor: "connected",
        what: "the media server of your own that lemonfiber is connected to",
        why: "Where it is, the certificate you agreed to, and what lemonfiber made there: the \
              account it signs in with and the SHA-256 of each key, never a key itself. So \
              lemonfiber changes only what it made there, and can take it away again.",
        secret: false,
        at: Paths::connected,
    },
    Entry {
        accessor: "unset",
        what: "which request service was emptied and is not set up yet",
        why: "Until lemonfiber set it up again it answers whoever opens its page first, so it is \
              kept stopped, and the next wiring of the stack sets it up.",
        secret: false,
        at: Paths::unset,
    },
    Entry {
        accessor: "unconnected",
        what: "how many connections between the services the last wiring left to be made",
        why: "A start says how many are left and which command makes them, until a wiring \
              leaves none.",
        secret: false,
        at: Paths::unconnected,
    },
    Entry {
        accessor: "repairs",
        what: "every repair lemonfiber carried out",
        why: "Each repair and what it came to, the ones that changed nothing included, so a \
              repair that keeps failing to hold a fault down can be seen for what it is.",
        secret: false,
        at: Paths::repairs,
    },
    Entry {
        accessor: "grants",
        what: "how long each member's devices may play",
        why: "The last day each member's client spoke to the media server. A grant lasts a \
              set number of days from then, and the devices on one that ran out are signed \
              out.",
        secret: false,
        at: Paths::grants,
    },
    Entry {
        accessor: "tuned",
        what: "the live streams opened for members",
        why: "Each live stream the media server opened for a member, with whom it was opened \
              for, the channel and what closes it, so one whose pass lapsed unrenewed, or a \
              removed member's, is closed. No pass is kept, and a stream is forgotten once it \
              is closed.",
        secret: false,
        at: Paths::tuned,
    },
    Entry {
        accessor: "acknowledged",
        what: "the words you have gone and looked up",
        why: "So a report names a word you already know instead of explaining it again. What \
              one person has been told is not what another has, which is why this is kept here \
              rather than beside the stack.",
        secret: false,
        at: Paths::acknowledged,
    },
];
