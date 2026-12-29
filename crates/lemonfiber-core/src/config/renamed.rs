//! The name an earlier release printed a credential of the core's own under.

/// The name an earlier release printed the media server's administrator password under.
const EARLIER_MEDIA_SERVER_ADMIN_PASSWORD: &str = "Jellyfin administrator password";

/// What an operator asking for a credential by the name an earlier release printed it
/// under asks for now, in lower case, where they asked by one.
pub(crate) fn asked_now(asked: &str) -> Option<String> {
    (asked.to_lowercase() == EARLIER_MEDIA_SERVER_ADMIN_PASSWORD.to_lowercase())
        .then(|| crate::credential::MEDIA_SERVER_ADMIN_PASSWORD_NAME.to_lowercase())
}

#[cfg(test)]
mod tests;
