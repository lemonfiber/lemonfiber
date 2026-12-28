//! The `PLUGIN` codes of a credential granted to a third-party plugin.

codes! {
    /// Raised when a third-party plugin declares a secret of another service that names no
    /// capability of its own it is for.
    UNAIMED_CROSSING = "PLUGIN-46" {
        severity: Error,
        status: 403,
        since: "0.18.0",
        meaning: "A third-party plugin is granted another service's credential only for a \
            capability it fills, one credential for each, and this secret names none with for. \
            Nothing was written.",
        remedy: "Take it up with whoever published the plugin: each secret of another service \
            names the capability of the plugin's own it is for.",
        household: fault,
    }
    /// Raised when a grant asked to be revoked is not one the plugin holds, or one asked to
    /// be given is not one it waits for.
    NO_GRANT = "PLUGIN-47" {
        severity: Error,
        status: 404,
        since: "0.18.0",
        meaning: "The plugin holds no grant of that credential to revoke, or waits for none to \
            be given, so nothing was changed. The message names the grants it holds and those it \
            waits for.",
        remedy: "See every grant and every one waiting on lemonfiber credentials, and revoke or \
            grant one by the plugin and the credential it names.",
        household: fault,
    }
    /// Raised where a credential of the operator's that the core hands a capability's filler
    /// waits for a grant before it is handed to a third-party plugin's service.
    GRANT_WAITING = "PLUGIN-57" {
        severity: Warning,
        status: 409,
        since: "0.20.0",
        meaning: "A third-party plugin's service fills a capability the core hands one of your \
            own credentials to, the Usenet login or the indexer key, and you have not approved \
            it for that plugin, so the service is not handed it and what it does with it does not \
            happen. The message names each credential, the plugin and the service.",
        remedy: "Grant it with lemonfiber credentials grant <plugin> <setting> where you trust \
            the plugin with it, or choose another filler for the capability.",
        household: fault,
    }
    /// Raised when an install or an update brings a service that has to reach lemonfiber from
    /// behind its fence and does not approve it, or a plugin asks for that approval itself.
    CORE_UNAPPROVED = "PLUGIN-58" {
        severity: Error,
        status: 403,
        since: "0.20.0",
        meaning: "A service of the plugin tells lemonfiber what happened, or draws the numbers \
            it keeps, and runs behind a fence that refuses this machine, so it reaches \
            lemonfiber only where the operator approves core@<plugin>. Nothing was installed \
            or changed. The message names each service, what it reaches lemonfiber for, and \
            that approval. No start approves it, and no plugin may ask for it itself.",
        remedy: "Answer the offer again with core@<plugin> approved beside it, or leave the \
            plugin as it is.",
        household: fault,
    }
    /// Raised where a service that reaches lemonfiber from behind its fence is not let to, or
    /// its fence is not opened to where lemonfiber answers.
    CORE_HELD_OFF = "PLUGIN-59" {
        severity: Warning,
        status: 409,
        since: "0.20.0",
        meaning: "A service that tells lemonfiber what happened, or draws the numbers it keeps, \
            runs behind a fence, and you have not let its plugin reach lemonfiber, or its fence \
            is not opened to the port lemonfiber answers on, or nothing of lemonfiber answers \
            there now. The message names each service and which of these it is.",
        remedy: "Let the plugin reach lemonfiber with lemonfiber credentials grant <plugin> \
            core, have it answered with lemonfiber hosting install metrics, or start the stack \
            again with lemonfiber up.",
        household: fault,
    }
}
