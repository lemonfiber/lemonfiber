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
}
