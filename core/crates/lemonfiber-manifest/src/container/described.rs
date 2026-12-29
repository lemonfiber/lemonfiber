//! What a setting, or one of its choices, says it is for, and what those words may hold.
//!
//! A description is written by whoever wrote the manifest and read by the operator on every
//! surface, so it is held to what each of them shows as it is: one paragraph of plain text,
//! short enough to sit beside the setting, with nothing in it a reader cannot see.

/// The most characters a description holds.
pub const LONGEST_DESCRIPTION: usize = 280;

/// What is wrong with `text` as a description, where anything is: nothing in it, more than
/// [`LONGEST_DESCRIPTION`] characters, or a character no surface shows as it is.
#[must_use]
pub fn undescribed(text: &str) -> Option<String> {
    if text.trim().is_empty() {
        return Some("says nothing; leave the description out instead".to_owned());
    }
    let length = text.chars().count();
    if length > LONGEST_DESCRIPTION {
        return Some(format!(
            "is {length} characters long, and a description holds at most {LONGEST_DESCRIPTION}"
        ));
    }
    text.chars()
        .find(|letter| letter.is_control() || draws_nothing(*letter))
        .map(|hidden| {
            format!(
                "holds U+{:04X}; a description is one paragraph of plain text, with no line \
                 break, no tab and no character that draws nothing",
                u32::from(hidden)
            )
        })
}

/// Whether a character is a format character or a default-ignorable one, which draws
/// nothing where it stands.
///
/// The union of `Cf` and `Default_Ignorable_Code_Point` as Unicode 16 assigns them,
/// written out because the standard library answers neither.
#[must_use]
pub const fn draws_nothing(letter: char) -> bool {
    matches!(
        letter,
        '\u{ad}'
            | '\u{34f}'
            | '\u{600}'..='\u{605}'
            | '\u{61c}'
            | '\u{6dd}'
            | '\u{70f}'
            | '\u{890}'..='\u{891}'
            | '\u{8e2}'
            | '\u{115f}'..='\u{1160}'
            | '\u{17b4}'..='\u{17b5}'
            | '\u{180b}'..='\u{180f}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{3164}'
            | '\u{fe00}'..='\u{fe0f}'
            | '\u{feff}'
            | '\u{ffa0}'
            | '\u{fff0}'..='\u{fffb}'
            | '\u{110bd}'
            | '\u{110cd}'
            | '\u{13430}'..='\u{1343f}'
            | '\u{1bca0}'..='\u{1bca3}'
            | '\u{1d173}'..='\u{1d17a}'
            | '\u{e0000}'..='\u{e0fff}'
    )
}

#[cfg(test)]
mod tests;
