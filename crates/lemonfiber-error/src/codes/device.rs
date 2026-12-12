codes! {
    /// Raised when a device key is asked for under a word that cannot name one.
    NOT_A_DEVICE_NAME = "DEVICE-1" {
        severity: Error,
        status: 400,
        since: "0.18.0",
        meaning: "That word cannot name a device key. A device key's name travels in an \
            address, an alert and the journal, so it is lower-case letters, digits, dots, dashes \
            and underscores, beginning with a letter or a digit, and at most 64 characters.",
        remedy: "Name it after the phone that holds it, as in pixel-8.",
        household: fault,
    }
    /// Raised when a device key is registered under a name another device key holds.
    DEVICE_NAME_TAKEN = "DEVICE-2" {
        severity: Error,
        status: 409,
        since: "0.18.0",
        meaning: "A device key by that name is already registered, or was and has been revoked. \
            A name identifies one device key for good, so an alert or a journal entry naming \
            it means the same key.",
        remedy: "Register it under another name.",
        household: fault,
    }
    /// Raised when a device key is registered with a public half another device key holds.
    PUBLIC_HALF_TAKEN = "DEVICE-3" {
        severity: Error,
        status: 409,
        since: "0.18.0",
        meaning: "That public half is already registered, under the name the message gives. A \
            revoked device key is never made good again, so its public half is not registered \
            a second time.",
        remedy: "Make a new key pair on the phone and register that.",
        household: fault,
    }
    /// Raised when the public half given is not a P-256 key.
    NOT_P256 = "DEVICE-4" {
        severity: Error,
        status: 400,
        since: "0.18.0",
        meaning: "That public half is not a P-256 key. A device key is the public half of a \
            P-256 key pair, as its SubjectPublicKeyInfo in base64url.",
        remedy: "Make the key pair on the P-256 curve, and send its SubjectPublicKeyInfo.",
        household: fault,
    }
    /// Raised when a device key is registered with no attestation.
    NO_ATTESTATION = "DEVICE-5" {
        severity: Error,
        status: 400,
        since: "0.18.0",
        meaning: "A device key was registered with no attestation. A key nothing vouches for \
            is treated as one held in software, which a device key may not be.",
        remedy: "Send the platform's attestation of where the key lives with it.",
        household: fault,
    }
    /// Raised when an attestation does not verify, or does not cover the public half.
    ATTESTATION_UNVERIFIED = "DEVICE-6" {
        severity: Error,
        status: 400,
        since: "0.18.0",
        meaning: "The attestation does not verify against the platform roots this build \
            ships, or it does not cover the public half that was sent, so nothing vouches for \
            where the key lives.",
        remedy: "Make a new key pair on the phone and register it with the attestation the \
            platform gives for it.",
        household: fault,
    }
    /// Raised when an attestation places the key in software, or says it was not made in
    /// the hardware that keeps it.
    IN_SOFTWARE = "DEVICE-7" {
        severity: Error,
        status: 400,
        since: "0.18.0",
        meaning: "The attestation places the key in software, or says it was made outside the \
            hardware and taken in. A device key has to be made and kept in the phone's \
            hardware, StrongBox, the Secure Enclave or the trusted environment, where the \
            operating system cannot read it.",
        remedy: "Make the key on a phone that holds keys in hardware, or mint the key at the \
            stack's terminal.",
        household: fault,
    }
    /// Raised when an attestation names an app this stack does not trust.
    UNTRUSTED_APP = "DEVICE-8" {
        severity: Error,
        status: 403,
        since: "0.18.0",
        meaning: "The attestation names an app this stack does not trust. A device key is \
            registered only from the official companion or from a build the operator has \
            added to LEMONFIBER_DEVICE_KEY_APPS.",
        remedy: "Add the build's identity with lemonfiber settings set \
            LEMONFIBER_DEVICE_KEY_APPS, if it is a build you made.",
        household: fault,
    }
    /// Raised when a device key named is not registered, or was revoked.
    NOT_REGISTERED = "DEVICE-9" {
        severity: Error,
        status: 404,
        since: "0.18.0",
        meaning: "No active device key goes by that name: none was registered under it, or it \
            was revoked.",
        remedy: "Register the phone's key again, which asks for the password once.",
        household: fault,
    }
    /// Raised when a mint carries a challenge that does not stand.
    CHALLENGE_NOT_STANDING = "DEVICE-10" {
        severity: Warning,
        status: 403,
        since: "0.18.0",
        meaning: "That challenge proves nothing: it was never issued, it was used already, \
            its minute has passed, or it was issued to another session or device key. Which \
            of these is not said.",
        remedy: "Ask for a new challenge and sign the mint within a minute.",
        household: fault,
    }
    /// Raised when a mint's signature does not verify against the device key.
    SIGNATURE_WRONG = "DEVICE-11" {
        severity: Error,
        status: 401,
        since: "0.18.0",
        meaning: "The signature does not verify against the device key's public half over \
            that challenge and that mint. It counts against the limit wrong passwords meet.",
        remedy: "Sign the challenge with the mint's name, scope, purpose and kind exactly as \
            sent, in the form the contract publishes.",
        household: fault,
    }
    /// Raised when this machine would not supply the bytes a challenge is made of.
    NO_CHALLENGE = "DEVICE-12" {
        severity: Error,
        status: 500,
        since: "0.18.0",
        meaning: "lemonfiber could not make a challenge. A challenge is unpredictable bytes this \
            machine supplies, and it would not supply them.",
        remedy: "Try again. If it happens twice, the operating system's own random source is \
            at fault.",
        household: fault,
    }
    /// Raised when an attestation's chain carries a certificate Google lists as revoked or
    /// suspended.
    ATTESTATION_REVOKED = "DEVICE-13" {
        severity: Error,
        status: 403,
        since: "0.18.0",
        meaning: "A certificate in the chain vouching for the key is one Google lists as \
            revoked or suspended, in the snapshot of its attestation status list this build \
            carries. A key it vouches for cannot be told from one made outside a phone's \
            hardware.",
        remedy: "Mint the key at the stack's terminal instead.",
        household: fault,
    }
    /// Raised when a browser's registration carries no attestation, or one the
    /// authenticator made of itself.
    NO_BROWSER_ATTESTATION = "DEVICE-14" {
        severity: Error,
        status: 400,
        since: "0.20.0",
        meaning: "The browser sent no attestation, or one the authenticator signed with the \
            very key it made. Nothing then vouches that the key was made in an authenticator's \
            hardware rather than by a program pretending to be one.",
        remedy: "Register with a security key or a platform authenticator whose maker attests \
            it, and let the browser pass its attestation on when asked.",
        household: fault,
    }
    /// Raised when a browser's attestation does not verify, or chains to no root the
    /// imported metadata lists for its model.
    BROWSER_ATTESTATION_UNVERIFIED = "DEVICE-15" {
        severity: Error,
        status: 400,
        since: "0.20.0",
        meaning: "The browser's attestation does not verify, or it chains to no attestation \
            root the imported authenticator metadata lists for its model, so nothing vouches \
            for where the key lives.",
        remedy: "Register again with the same authenticator. If it is refused again, import \
            the newest authenticator metadata file and try once more.",
        household: fault,
    }
    /// Raised when a browser registers a key and no authenticator metadata is imported.
    NO_METADATA = "DEVICE-16" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "No authenticator metadata is imported. A browser's key is read against the \
            file the FIDO Alliance's Metadata Service publishes, which says where each \
            authenticator model keeps its keys, and lemonfiber fetches nothing to learn it.",
        remedy: "Download the file from https://mds3.fidoalliance.org/ and import it with \
            lemonfiber device-key metadata, or from the console.",
        household: fault,
    }
    /// Raised when the imported metadata does not list a browser's authenticator model.
    MODEL_UNLISTED = "DEVICE-17" {
        severity: Error,
        status: 403,
        since: "0.20.0",
        meaning: "The imported authenticator metadata does not list this authenticator model, \
            by the AAGUID the message gives, so nothing says where it keeps its keys.",
        remedy: "Import the newest authenticator metadata file. If it still does not list the \
            model, register a different security key.",
        household: fault,
    }
    /// Raised when the imported metadata gives a model neither attachment hint.
    NO_ATTACHMENT = "DEVICE-18" {
        severity: Error,
        status: 403,
        since: "0.20.0",
        meaning: "The imported authenticator metadata says neither that this model is built \
            into a device nor that it is a separate security key, so its backing cannot be \
            said.",
        remedy: "Register a different security key or platform authenticator.",
        household: fault,
    }
    /// Raised when the imported metadata gives a model a compromised latest status.
    MODEL_COMPROMISED = "DEVICE-19" {
        severity: Error,
        status: 403,
        since: "0.20.0",
        meaning: "The imported authenticator metadata's latest word on this model is that it \
            is revoked, that its attestation key leaked, or that its keys or its check of the \
            user can be got round. A key it made proves nothing.",
        remedy: "Register a different security key or platform authenticator.",
        household: fault,
    }
    /// Raised when a browser's key is a passkey that may sync to other devices.
    SYNCED_PASSKEY = "DEVICE-20" {
        severity: Error,
        status: 400,
        since: "0.20.0",
        meaning: "That key is a passkey that may be copied to the account's other devices, so \
            it does not stay in the one authenticator that made it, as a device key has to.",
        remedy: "Register a security key, or choose to keep the key on this device only when \
            the browser asks where to save it.",
        household: fault,
    }
    /// Raised when a browser's authenticator did not verify the user.
    USER_NOT_VERIFIED = "DEVICE-21" {
        severity: Error,
        status: 400,
        since: "0.20.0",
        meaning: "The authenticator did not check who was using it, by a code, a fingerprint or \
            a face, so whoever holds it could prove the operator.",
        remedy: "Set a code or a fingerprint on the security key, or unlock the device the \
            authenticator is built into, and register again.",
        household: fault,
    }
    /// Raised when a browser's registration or assertion was made for another site.
    NOT_THE_CONSOLE = "DEVICE-22" {
        severity: Error,
        status: 400,
        since: "0.20.0",
        meaning: "The browser made that key or signature at another address, or for another \
            site, than this console's own.",
        remedy: "Open the console at its own address, by its name over https, and try again.",
        household: fault,
    }
    /// Raised when a browser's authenticator model is not on the trusted list.
    UNTRUSTED_MODEL = "DEVICE-23" {
        severity: Error,
        status: 403,
        since: "0.20.0",
        meaning: "That authenticator model, by the AAGUID the message gives, is not one this \
            stack trusts. A browser's key is registered only from a model the operator has \
            added to LEMONFIBER_DEVICE_KEY_AUTHENTICATORS.",
        remedy: "Add the model with lemonfiber settings set \
            LEMONFIBER_DEVICE_KEY_AUTHENTICATORS, if it is one you hold.",
        household: fault,
    }
    /// Raised when a browser's key is not an ES256 P-256 key.
    NOT_ES256 = "DEVICE-24" {
        severity: Error,
        status: 400,
        since: "0.20.0",
        meaning: "The authenticator made a key of another kind than an elliptic-curve key on \
            the P-256 curve, the one kind a device key may be.",
        remedy: "Register a security key or platform authenticator that makes P-256 keys.",
        household: fault,
    }
    /// Raised when a file imported as authenticator metadata is not a signed metadata file.
    NOT_METADATA = "DEVICE-25" {
        severity: Error,
        status: 400,
        since: "0.20.0",
        meaning: "That file is not the signed authenticator metadata the FIDO Alliance's \
            Metadata Service publishes.",
        remedy: "Download the file from https://mds3.fidoalliance.org/ and import it as it \
            came, unchanged.",
        household: fault,
    }
    /// Raised when authenticator metadata's signature or chain does not verify.
    METADATA_UNVERIFIED = "DEVICE-26" {
        severity: Error,
        status: 400,
        since: "0.20.0",
        meaning: "That file's signature does not verify, it was not signed by a certificate \
            issued to mds.fidoalliance.org, or that certificate does not chain to the GlobalSign \
            root certificate this build ships, the one root lemonfiber reads it against. It was \
            changed, or it is not the Metadata Service's.",
        remedy: "Download the file again from https://mds3.fidoalliance.org/ and import it as \
            it came.",
        household: fault,
    }
    /// Raised when authenticator metadata's chain is outside its dates.
    METADATA_DATED = "DEVICE-27" {
        severity: Error,
        status: 400,
        since: "0.20.0",
        meaning: "A certificate the file is signed under has expired or is not valid yet, by \
            this machine's clock.",
        remedy: "Check this machine's clock, then download the newest file from \
            https://mds3.fidoalliance.org/ and import it.",
        household: fault,
    }
    /// Raised when authenticator metadata is older than the file kept.
    METADATA_OLDER = "DEVICE-28" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "That file is older than the authenticator metadata already imported: its \
            serial number is lower. Importing it would bring back what a newer file changed.",
        remedy: "Download the newest file from https://mds3.fidoalliance.org/ and import that.",
        household: fault,
    }
    /// Raised when a browser's assertion carries a sign count that did not rise.
    COUNT_DID_NOT_RISE = "DEVICE-29" {
        severity: Error,
        status: 401,
        since: "0.20.0",
        meaning: "The authenticator's count of its signatures did not rise since the last one \
            it made, which is what a copy of the authenticator would show. Nothing was minted, \
            and the operator was alerted.",
        remedy: "If nobody copied the security key, revoke the device key and register it \
            again.",
        household: fault,
    }
}
