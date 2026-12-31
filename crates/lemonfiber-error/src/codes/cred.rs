codes! {
    /// Raised when a service answers and refuses the credential it generated itself.
    CREDENTIAL_REJECTED = "CRED-1" {
        severity: Error,
        status: 500,
        since: "0.2.0",
        meaning: "A service answered and refused the credential it generated itself. The key in \
            its configuration no longer matches the one the running service expects, usually \
            because the configuration was regenerated after the service last started.",
        remedy: "Restart the service so it reloads its configuration, then check again: \
            lemonfiber restart.",
        household: fault,
    }
    /// Raised when the indexer answers and refuses the key it was given.
    INDEXER_REJECTED = "CRED-2" {
        severity: Error,
        status: 500,
        since: "0.2.0",
        meaning: "The indexer answered and rejected the API key configured for it. The key is \
            wrong, expired, or for a different indexer — searches through it come back empty.",
        remedy: "Correct the indexer's API key in configuration, then check again.",
        household: fault,
    }
    /// Raised when the indexer authenticates the key but cannot serve it right now.
    INDEXER_LIMITED = "CRED-3" {
        severity: Warning,
        status: 500,
        since: "0.2.0",
        meaning: "The indexer accepted the key and would not serve the request — usually a rate \
            or quota limit that lifts on its own. The key is not wrong.",
        remedy: "Leave it a while and check again.",
        household: fault,
    }
    /// Raised where a replacement of the media server's internal certificate answers an
    /// offer that is not the one a fresh reading builds.
    REPLACEMENT_MOVED = "CRED-4" {
        severity: Warning,
        status: 400,
        since: "0.18.0",
        meaning: "What was agreed to is not what replacing the certificate would do now: the \
            certificate in force, who is handed the new one, or the media server has changed \
            since it was read, so nothing was replaced.",
        remedy: "Read the replacement again, and answer the offer it gives now.",
        household: fault,
    }
    /// Raised where the media server holds a key or account under one of the stack's
    /// services' names that lemonfiber did not make or no longer knows.
    ASTRAY = "CRED-5" {
        severity: Warning,
        status: 500,
        since: "0.18.0",
        meaning: "The media server holds a key or account under the name of one of the stack's \
            own services, and lemonfiber did not make it or no longer knows it. lemonfiber \
            leaves it alone: it uses and removes only what it made, so one it does not know \
            stays until somebody removes it. The message names the media server, what it holds \
            and where in the media server it is removed.",
        remedy: "If nobody here made it, remove it in the media server where the message says.",
        household: fault,
    }
    /// Raised where a credential given to be kept is refused by the service it is for.
    GIVEN_REJECTED = "CRED-6" {
        severity: Error,
        status: 400,
        since: "0.19.2",
        meaning: "The service answered and refused the credential given, so it was not kept. A \
            credential is kept only once it is proven, and whatever was in force before is \
            still in force.",
        remedy: "Correct the credential, then try it again.",
        household: fault,
    }
    /// Raised where a credential given to be kept cannot be proven, because nothing
    /// answered for the service it is for.
    GIVEN_UNANSWERED = "CRED-7" {
        severity: Error,
        status: 502,
        since: "0.19.2",
        meaning: "Nothing answered for the service, so the credential given could not be \
            proven and was not kept. A credential is kept only once it is proven, and whatever \
            was in force before is still in force.",
        remedy: "Check the service is reachable, then try again once it answers.",
        household: fault,
    }
    /// Raised where the media server takes none of the passwords lemonfiber holds for its
    /// administrator.
    ADMINISTRATOR_REFUSED = "CRED-8" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "The media server takes none of the passwords lemonfiber holds for its \
            administrator, usually because the password was changed in the media server itself. \
            lemonfiber can do nothing there until it holds one that works. The media server \
            keeps playing.",
        remedy: "Set a new password for that account in the media server, record it with \
            lemonfiber config set, which asks for it, then run lemonfiber seed. The message \
            names the account and the setting.",
        household: fault,
    }
    /// Raised where a credential written in the environment file is not in force: it could not be
    /// moved to the secret store, or that store holds another value for it.
    UNFILED = "CRED-11" {
        severity: Warning,
        status: 500,
        since: "0.20.0",
        meaning: "A credential stands in lemonfiber's settings file and is not used from there: \
            lemonfiber reads credentials from its secret store alone. Either it could not be \
            moved to that store, or the store holds another value, which stays in force.",
        remedy: "Where it could not be moved, do what the message says about the file that stood \
            in the way, and the next command moves it. Where the store holds another value, take \
            the new one with lemonfiber config set, which asks for it, or delete the line to \
            keep the stored one. The message names each setting, never its value.",
        household: fault,
    }
    /// Raised where the credentials of two services would be kept under one name.
    NAME_SHARED = "CRED-12" {
        severity: Warning,
        status: 500,
        since: "0.20.0",
        meaning: "Two services hold the same number in LEMONFIBER_CREDENTIAL_ORDINALS, the \
            setting that tells the credentials of services doing the same work apart. Their \
            credentials would be kept under one name, so lemonfiber keeps and reads neither.",
        remedy: "Set LEMONFIBER_CREDENTIAL_ORDINALS to what the message says, which gives each \
            its own number. The message names the services.",
        household: fault,
    }
}
