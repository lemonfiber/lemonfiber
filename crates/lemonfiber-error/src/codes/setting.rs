codes! {
    /// Raised where nothing in this stack reads a setting by the name given.
    NO_SUCH_SETTING = "SETTING-1" {
        severity: Error,
        status: 404,
        leaves: Validation,
        since: "0.18.0",
        meaning: "No service in this stack reads a setting by that name, and it is not one of \
            the core's own, so writing it would record a value nothing reads. Nothing was \
            changed.",
        remedy: "List the settings with lemonfiber settings.",
        household: fault,
    }
    /// Raised where the name given is a secret's, which this command never writes.
    A_SECRET = "SETTING-2" {
        severity: Error,
        status: 400,
        leaves: Validation,
        since: "0.18.0",
        meaning: "That name is a secret's. What is typed on a command line may stay in the \
            shell's history, so a secret is given there by its name alone, and only the parts \
            of a VPN login are given together with settings. Nothing was changed.",
        remedy: "Enter it with lemonfiber settings secret <secret>, which asks for its value.",
        household: fault,
    }
    /// Raised where the name given belongs to the other of the two commands that write
    /// settings.
    TAKEN_ELSEWHERE = "SETTING-3" {
        severity: Error,
        status: 400,
        leaves: Validation,
        since: "0.18.0",
        meaning: "One name has one writer. That name is taken by the other of lemonfiber \
            settings and lemonfiber config, so nothing was changed; the message names the \
            command and the name that take it.",
        remedy: "Run the command the message names.",
        household: fault,
    }
    /// Raised where a value cannot be written as the setting asked for.
    UNWRITABLE_VALUE = "SETTING-4" {
        severity: Error,
        status: 400,
        leaves: Validation,
        since: "0.18.0",
        meaning: "The value cannot be written as that setting: a setting is one line with no \
            control character, and a core setting is held to the form its table names. \
            Nothing was changed.",
        remedy: "Give the value on one line, in the form the message names.",
        household: fault,
    }
    /// Raised when a change answers an offer read against settings that have since moved.
    SETTINGS_MOVED = "SETTING-5" {
        severity: Error,
        status: 400,
        since: "0.18.0",
        meaning: "The change answers a reading of the settings that has since moved, or a \
            document it regenerates changed while it was being made. Agreeing to it now would \
            be agreeing to something nobody saw, so nothing was changed; the message names \
            what moved.",
        remedy: "Read the change again, and answer the name it prints.",
        household: fault,
    }
    /// Raised where the setting already holds what the change asks for.
    ALREADY_HOLDS = "SETTING-6" {
        severity: Advisory,
        status: 400,
        since: "0.18.0",
        meaning: "The setting already holds what was asked for, so nothing was changed, and \
            nothing needed to be.",
        remedy: "Nothing to do. lemonfiber settings lists what each setting holds.",
        household: fault,
    }
    /// Raised where a change would leave a setting holding a value outside its choices.
    OUTSIDE_ITS_CHOICES = "SETTING-7" {
        severity: Error,
        status: 400,
        leaves: Validation,
        since: "0.18.0",
        meaning: "A setting would hold a value that is not one of its choices, given what the \
            other settings it depends on would hold. Nothing was changed; the message names \
            the setting, the value and the choices it has.",
        remedy: "Give one of the choices the message names, moving the settings it depends \
            on in the same act where they have to change too.",
        household: fault,
    }
    /// Raised where a service is held back until the operator gives what it needs to start.
    HELD_BACK = "SETTING-8" {
        severity: Warning,
        status: 409,
        since: "0.18.0",
        meaning: "A service is held back until the operator gives what it needs to start: a \
            setting only the operator holds, a secret nobody has entered, or a setting holding \
            a value outside its choices. The rest of the stack runs, and so does nothing that \
            runs through the service; the message names each service and what it waits for.",
        remedy: "Give each setting the message names with lemonfiber settings set, and each \
            secret with lemonfiber settings secret; the act that gives the last thing a service \
            waits for starts it.",
        household: fault,
    }
    /// Raised where `PLEX_LINK_MODE` would enter or leave `owner` for a request service already
    /// set up.
    OWNER_SET_UP = "SETTING-9" {
        severity: Error,
        status: 409,
        leaves: Validation,
        since: "0.18.0",
        meaning: "PLEX_LINK_MODE would enter or leave owner, which changes which Plex account \
            the request service's owner is, and the request service is already set up. It \
            keeps the owner it was set up with and lemonfiber never sets it up again, so \
            nothing was changed.",
        remedy: "Keep the mode, or move between managed and fronted, which share an owner. \
            Entering or leaving owner takes setting the request service up again.",
        household: fault,
    }
    /// Raised on every diagnosis while `PLEX_LINK_MODE` is `owner`, as a standing notice.
    OWNER_HELD = "SETTING-10" {
        severity: Warning,
        status: 409,
        since: "0.18.0",
        meaning: "PLEX_LINK_MODE is owner, so the request service, a household-tier service, \
            holds a token of your own Plex account. Anything that took the request service \
            over could act as that account at plex.tv, claiming and sharing servers and \
            reading the account. You chose this, and it is said on every diagnosis while it \
            stands.",
        remedy: "Signing the request service's device out at plex.tv takes the token back. \
            Only before the request service is set up can the mode move to managed or \
            fronted, which hold no token of yours.",
        household: fault,
    }
    /// Raised where no installed service's environment names a secret by the name given.
    NO_SUCH_SECRET = "SETTING-11" {
        severity: Error,
        status: 404,
        leaves: Validation,
        since: "0.20.0",
        meaning: "No installed service's environment names a secret by that name, so a value \
            entered for it would be read by nothing. Nothing was changed.",
        remedy: "List the secrets and the services held back for one with lemonfiber \
            settings.",
        household: fault,
    }
    /// Raised where the secret named is not one the operator enters: lemonfiber mints it, a
    /// recipe keeps it, or it is a credential granted from another service.
    NOT_ENTERED = "SETTING-12" {
        severity: Error,
        status: 400,
        leaves: Validation,
        since: "0.20.0",
        meaning: "That secret is not one the operator enters. lemonfiber mints it, a plugin's \
            recipe keeps it, or it is another service's credential granted to cross; the \
            message says which. Nothing was changed.",
        remedy: "Leave it to what holds it. A credential granted from another service is given \
            with lemonfiber credentials grant.",
        household: fault,
    }
    /// Raised where the secret named already holds a value.
    SECRET_HELD = "SETTING-13" {
        severity: Error,
        status: 409,
        leaves: Validation,
        since: "0.20.0",
        meaning: "That secret already holds a value, and nothing tries a new one before it is \
            kept. Entering one takes only what is missing and replaces nothing, so nothing was \
            changed.",
        remedy: "lemonfiber credentials --rotate, with its name, says how it is replaced.",
        household: fault,
    }
    /// Raised where no service waits for the secret named.
    NOT_WAITED_FOR = "SETTING-14" {
        severity: Error,
        status: 409,
        leaves: Validation,
        since: "0.20.0",
        meaning: "No service is waiting for that secret now, and no adapter runs without it: \
            none needs it to start, or the settings it is asked under do not hold what it \
            needs. A value is entered only for a secret a service waits for or an adapter can \
            be handed, so nothing was changed.",
        remedy: "List the services held back, and what each waits for, with lemonfiber \
            settings.",
        household: fault,
    }
    /// Raised where a secret's value entered is empty or spans more than one line.
    UNWRITABLE_SECRET = "SETTING-15" {
        severity: Error,
        status: 400,
        leaves: Validation,
        since: "0.20.0",
        meaning: "The value entered is empty or spans more than one line, which no secret is \
            held as. Nothing was changed.",
        remedy: "Enter the value again, on one line.",
        household: fault,
    }
    /// Raised where a setting naming more addresses a service answers at holds an entry that is
    /// not one.
    NO_ADDRESS = "SETTING-16" {
        severity: Warning,
        status: 409,
        since: "0.20.0",
        meaning: "A setting naming more addresses a service answers at holds an entry that is \
            not a host name or an IP address, with or without a port. The service is not told \
            that entry, so a page opened there does not fill in; every other address keeps \
            working. The message names the setting and the entry.",
        remedy: "Record the setting again with lemonfiber settings set, each address as a host \
            name or an IP address, with or without a port, and a comma between them.",
        household: fault,
    }
    /// Raised where one part of a login is given without the rest of it, and where the provider
    /// moves without the login that goes with it.
    HALF_A_LOGIN = "SETTING-17" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "A VPN login is tried before it is kept, and a tunnel opens only with every \
            part of it, at the provider it is for. A part was not given, or the provider was \
            to change while the login held is for the one before it. Nothing was changed.",
        remedy: "Give every part in one act: lemonfiber settings set takes the name of each, \
            and asks for the values. The message names them.",
        household: fault,
    }
}
