codes! {
    /// Raised where an automation the stack does not run was asked about or asked to act.
    NOT_RUN = "AUTOMATION-1" {
        severity: Error,
        status: 404,
        since: "0.20.0",
        meaning: "The stack does not run that automation: nothing fills the capability it runs \
            on. The read exists; what it reads is not here.",
        remedy: "Install a plugin that fills it, or ask lemonfiber automations for the \
            automations this stack runs.",
        household: fault,
    }
    /// Raised when a metrics query arrives without the key the core minted for the renderer.
    QUERY_REFUSED = "AUTOMATION-2" {
        severity: Error,
        status: 401,
        since: "0.20.0",
        meaning: "The metrics store is read only by the renderer, with the key the core minted \
            for it when it provisioned it. Nothing was read.",
        remedy: "Provision the renderer again, so it is handed its key.",
        household: fault,
    }
    /// Raised where deleting the viewing history left a day of it that cannot be read.
    HISTORY_LEFT = "AUTOMATION-3" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "A day's file of the viewing history could not be read, so what members \
            watched on it may still be kept. Every other day's was deleted for good.",
        remedy: "Remove the file of each day named, then delete the history again.",
        household: fault,
    }
}
