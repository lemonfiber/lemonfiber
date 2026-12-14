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
}
