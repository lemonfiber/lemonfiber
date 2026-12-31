//! Which characters are never drawn: a terminal obeys them, or shows nothing for them.

/// Whether a terminal would read this character as an instruction rather than as
/// something to draw.
///
/// The C0 range and delete, the C1 range that some emulators still act on, and the
/// Unicode separators that move a cursor without being control characters. Not
/// `is_control` alone: that misses C1 written as a single code point, which is the
/// form that survives a UTF-8 round trip through a service's JSON.
///
/// Then the two families that instruct without being control characters at all.
/// The bidirectional embeddings, overrides and isolates say which way the text
/// after them runs, so `\u{202e}` in a release name draws `gpj.exe` as `exe.jpg`
/// — the name on the screen is not the name in the queue, and the operator is
/// reading the attacker's version of it. And the characters that draw nothing at
/// all — the zero-width space, the byte-order mark, the soft hyphen, the word joiner
/// and invisible operators, the grapheme joiner, the Hangul fillers, the interlinear
/// annotation marks and the tag characters — which is how two names that differ by
/// one of them read as the same name, and how text can ride along unseen.
///
/// The marks that are *needed* to draw somebody's language are not here. A
/// zero-width joiner holds an emoji sequence together and separates a Persian
/// word's forms; the left-to-right and right-to-left marks settle which way a
/// neutral character leans in mixed text. None of those reverses a run — that
/// takes an override — and dropping them would misspell the name rather than
/// disarm it. Nor are the variation selectors, which choose how an emoji or an
/// ideograph is drawn rather than hide anything.
#[must_use]
pub const fn obeyed(character: char) -> bool {
    matches!(
        character,
        '\u{0}'..='\u{1f}'
            | '\u{7f}'..='\u{9f}'
            | '\u{ad}'
            | '\u{34f}'
            | '\u{115f}'..='\u{1160}'
            | '\u{17b4}'..='\u{17b5}'
            | '\u{180e}'
            | '\u{200b}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{3164}'
            | '\u{feff}'
            | '\u{ffa0}'
            | '\u{fff0}'..='\u{fffb}'
            | '\u{1bca0}'..='\u{1bca3}'
            | '\u{1d173}'..='\u{1d17a}'
            | '\u{e0000}'..='\u{e007f}'
    )
}
