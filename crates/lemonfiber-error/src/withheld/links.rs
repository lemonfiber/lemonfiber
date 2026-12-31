//! The secret of an invitation, withheld from an address that holds it.
//!
//! Whoever opens the address of an invitation's page may choose the password of the account it
//! is for. lemonfiber keeps the secret in it only as a hash, so no list of what is held names
//! it, and it is found by where it stands.

/// What stands in front of the secret: as a path is written, with its separators encoded, and
/// with them escaped in JSON.
const LEADING: [&str; 3] = ["/invitation/", "%2finvitation%2f", "\\/invitation\\/"];

/// `text` with the secret of every invitation's address in it written as `instead`.
#[must_use]
pub fn without_invitations(text: &str, instead: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let mut safe = String::new();
    let mut rest = text;
    while let Some(ahead) = secret_in(lower.get(text.len() - rest.len()..).unwrap_or_default()) {
        let (led, held) = rest.split_at(ahead);
        let ends = held.find(|one| !carries(one)).unwrap_or(held.len());
        safe.push_str(led);
        if ends > 0 {
            safe.push_str(instead);
        }
        rest = held.get(ends..).unwrap_or_default();
    }
    safe + rest
}

/// Where the first secret in `lower` begins, which is written in lower case.
fn secret_in(lower: &str) -> Option<usize> {
    LEADING
        .iter()
        .filter_map(|led| lower.find(led).map(|at| at + led.len()))
        .min()
}

/// Whether a secret in an address may be written with `character`.
fn carries(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '~' | '=' | '%' | '.')
}

#[cfg(test)]
mod tests;
