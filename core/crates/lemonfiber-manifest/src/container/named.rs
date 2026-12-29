//! The name a container knows itself by, where its manifest declares one, and the name a
//! dashboard's picture is given.

/// The field a service declares it in.
pub(super) const FIELD: &str = "container_hostname";

/// The most letters one DNS label holds.
const LABEL: usize = 63;

/// The words a program reading its own hostname as a number takes for one.
const NUMBERS: [&str; 3] = ["inf", "infinity", "nan"];

/// Whether `text` is one DNS label: lowercase letters, digits and hyphens, at most
/// sixty-three of them, starting and ending with a letter or a digit.
///
/// Lowercase only, although DNS is not case-sensitive: the label is also a container
/// name and a directory name, and a service written `Komga` in one place and `komga`
/// in another would be two directories on a case-sensitive disk and one address.
#[must_use]
pub fn is_label(text: &str) -> bool {
    let letters = |letter: char| letter.is_ascii_lowercase() || letter.is_ascii_digit();
    !text.is_empty()
        && text.len() <= LABEL
        && text.chars().all(|letter| letters(letter) || letter == '-')
        && text.starts_with(letters)
        && text.ends_with(letters)
}

/// The file types the dashboard's icon set ships its icons as.
const ICON_FILES: [&str; 3] = [".png", ".svg", ".webp"];

/// The prefixes naming an icon from the dashboard's icon sets rather than a file.
const ICON_SETS: [&str; 2] = ["mdi-", "si-"];

/// What the name of a picture ends with.
const PICTURE: &str = ".png";

/// Whether `text` is a picture's name: lowercase letters, digits, `.` and `-`, beginning
/// with a letter or a digit and ending `.png`.
///
/// Never an address or a path, which its alphabet keeps out: a picture is a file the stack
/// itself holds.
#[must_use]
pub fn is_picture(text: &str) -> bool {
    text.strip_suffix(PICTURE).is_some_and(|stem| {
        stem.starts_with(|letter: char| letter.is_ascii_lowercase() || letter.is_ascii_digit())
            && stem.chars().all(|letter| {
                letter.is_ascii_lowercase()
                    || letter.is_ascii_digit()
                    || letter == '.'
                    || letter == '-'
            })
    })
}

/// Whether `text` names an icon from the dashboard's own icon set, as a record an earlier
/// release wrote may: lowercase letters, digits, `.` and `-`, and a file name of one of its
/// types or a name from one of its sets. No manifest names one that is no picture.
///
/// Never an address, which its alphabet already keeps out: the page fetches nothing
/// a plugin points it at.
#[must_use]
pub fn is_icon(text: &str) -> bool {
    text.chars().all(|letter| {
        letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '.' || letter == '-'
    }) && (ICON_FILES
        .iter()
        .any(|kind| text.len() > kind.len() && text.ends_with(kind))
        || ICON_SETS
            .iter()
            .any(|set| text.len() > set.len() && text.starts_with(set)))
}

/// What is wrong with `icon` as the picture a service's dashboard entry names, or nothing:
/// the one rule a stack's service and a plugin's are both held to.
#[must_use]
pub fn no_picture(icon: &str) -> Option<String> {
    (!is_picture(icon)).then(|| {
        format!(
            "{icon:?} is not a picture's name: lowercase letters, digits, \".\" and \"-\", \
             beginning with a letter or a digit and ending .png; never an address, because the \
             page fetches nothing a manifest points it at"
        )
    })
}

/// What is wrong with `hostname` as the name a container knows itself by, or nothing.
///
/// One DNS label beginning with a letter, and none of the words a number is read from,
/// because a program reading its own hostname as a value would read `77e670703184`, or
/// `inf`, as a number rather than a name.
pub(super) fn wrong(hostname: &str) -> Option<String> {
    if !is_label(hostname) {
        return Some(format!(
            "{hostname} is not one DNS label of lowercase letters, digits and hyphens"
        ));
    }
    if !hostname.starts_with(|letter: char| letter.is_ascii_lowercase()) {
        return Some(format!("{hostname} does not begin with a letter"));
    }
    NUMBERS
        .iter()
        .any(|number| number.eq_ignore_ascii_case(hostname))
        .then(|| format!("{hostname} reads as a number"))
}

#[cfg(test)]
mod tests;
