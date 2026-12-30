codes! {
    /// Raised where a cleanup plan was asked while the record of playback cannot be read, its
    /// proof is not working, members' history is off, or a play that names no title was heard
    /// within the idle days.
    NO_WATCH_DATA = "CLEANUP-1" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "Cleanup chooses only from what the household watched and asked for, and that \
            cannot be read now, so no candidate is chosen. It never falls back to deleting on \
            age alone.",
        remedy: "Run lemonfiber playback-stats prove and put right what it names, or turn \
            members' history back on with LEMONFIBER_MEMBER_HISTORY; the message says which, and \
            from which day where only waiting helps.",
        household: fault,
    }
    /// Raised where a plan asked to be applied no longer matches what the library holds.
    PLAN_CHANGED = "CLEANUP-2" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "The plan was drawn again before anything was removed, and it differs from \
            the one confirmed, so nothing was removed.",
        remedy: "Read the plan as it stands now, answered with this refusal, and confirm that \
            one if it is still what should go.",
        household: fault,
    }
    /// Raised where a plan asked to be applied was never drawn or has been applied already.
    NO_SUCH_PLAN = "CLEANUP-3" {
        severity: Error,
        status: 404,
        since: "0.20.0",
        meaning: "No plan by that id is waiting: it was never drawn, or it was applied once \
            already. A confirmation covers one plan, once.",
        remedy: "Draw a plan with lemonfiber cleanup plan and apply the id it answers.",
        household: fault,
    }
    /// Raised where a plan was asked to be applied while the operator holds cleanup.
    HELD = "CLEANUP-4" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "Cleanup is held: plans are still drawn so what would go can be read, but \
            none is applied while LEMONFIBER_CLEANUP is held.",
        remedy: "Set LEMONFIBER_CLEANUP to on, then apply the plan again.",
        household: fault,
    }
}
