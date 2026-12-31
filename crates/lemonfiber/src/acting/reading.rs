//! Lines to read, and where in them the screen is.
//!
//! An answer is longer than a box over a dashboard. Every setting a stack declares
//! is dozens of lines, a trace is a season at a time, and a report cut to what fits
//! is a report whose end nobody can reach — so the box moves through the lines
//! rather than showing the first of them and counting the rest.
//!
//! Where it moves to is held as the row the box begins at, kept inside the rows
//! there are by whichever end it reaches. A box scrolled off its own end would be
//! empty over a screen that has plenty to say, and an operator who had scrolled
//! there would read that as the answer.
//!
//! Turning an answer into lines is here too, since a reading is what every answer
//! becomes: rendered by the renderer the command line reaches for the same answer,
//! so the two surfaces cannot come to say different things about one stack.

use std::cell::Cell;

use lemonfiber_error::Problem;
use lemonfiber_words::text::{plain, wrapped, Overrun};

use super::{Press, Stage, Wanted};
use crate::render::{Coded, Lines};

/// What is said where an answer is not the shape the question had.
const NOT_THE_ANSWER: &str = "This stack answered something other than what was asked of it.";

/// The key that leaves the screen for a moment, to show a link of the reading alone.
pub(crate) const LINK: char = 'l';

/// Said where a code would be, in a box it does not fit in whole.
const NO_ROOM: &str = "This box has no room for the code.";

/// Lines to read, and which of the rows they are drawn on the box begins at.
pub(crate) struct Reading {
    /// The lines, in the order they were rendered.
    lines: Vec<String>,
    /// The codes among them.
    codes: Vec<Coded>,
    /// The first row the box shows.
    at: usize,
    /// The rows and characters across of the box it was drawn in last, which decide how many
    /// rows there are to move over.
    room: Cell<(usize, usize)>,
    /// Which of the codes is shown alone next.
    next: usize,
}

impl From<Vec<String>> for Reading {
    fn from(lines: Vec<String>) -> Self {
        Self {
            lines,
            codes: Vec::new(),
            at: 0,
            room: Cell::new((usize::MAX, usize::MAX)),
            next: 0,
        }
    }
}

impl From<&Lines> for Reading {
    fn from(lines: &Lines) -> Self {
        Self {
            codes: lines.codes().to_vec(),
            ..Self::of(lines_of(lines))
        }
    }
}

impl Reading {
    /// A reading over these lines, beginning at the first.
    pub(crate) fn of(lines: Vec<String>) -> Self {
        Self::from(lines)
    }

    /// Add a line to the end of it, leaving the box where the operator put it.
    ///
    /// Where they put it rather than at the newest line: a reading that jumped to the
    /// end every time something arrived would move out from under somebody who had
    /// scrolled back to read an earlier one, which on a walk that says a step every
    /// few seconds is most of the time they are reading it.
    pub(crate) fn put(&mut self, line: String) {
        self.lines.push(line);
    }

    /// Move one row towards the beginning, or stay where it begins.
    pub(crate) fn back(&mut self) {
        self.at = self.at.min(self.last()).saturating_sub(1);
    }

    /// Move one row towards the end, or stay where it ends.
    ///
    /// The end is the last row rather than the one after it, so the box always has
    /// something in it.
    pub(crate) fn forward(&mut self) {
        self.at = self.at.saturating_add(1).min(self.last());
    }

    /// The last row there is to begin at, in the box it was drawn in last.
    fn last(&self) -> usize {
        self.drawn(self.room.get()).len().saturating_sub(1)
    }

    /// Every row of it in a box of this many rows, each this many characters across.
    ///
    /// A line too long for a row goes on in the next one: a personal link or what a yes
    /// comes to is worth nothing with a part of it left out. A code is drawn whole or not
    /// at all, since a camera reads none of one that is cut.
    fn drawn(&self, (rows, across): (usize, usize)) -> Vec<String> {
        let mut drawn = Vec::new();
        let mut at = 0;
        while let Some(line) = self.lines.get(at) {
            let code = self
                .codes
                .iter()
                .find(|code| code.at == at && !code.drawn.is_empty());
            let Some(code) = code else {
                drawn.extend(folded(line, across));
                at += 1;
                continue;
            };
            let fits = code.drawn.len() <= rows
                && code.drawn.iter().all(|row| row.chars().count() <= across);
            if fits {
                drawn.extend(code.drawn.iter().cloned());
            } else {
                drawn.extend(folded(NO_ROOM, across));
            }
            at += code.drawn.len();
        }
        drawn
    }

    /// What a box of this many rows, each this many characters across, shows, and how many
    /// rows lie either side of it.
    pub(crate) fn window(&self, rows: usize, across: usize) -> (Vec<String>, usize, usize) {
        self.room.set((rows, across));
        let drawn = self.drawn((rows, across));
        let above = self.at.min(drawn.len().saturating_sub(1));
        let shown: Vec<String> = drawn.iter().skip(above).take(rows).cloned().collect();
        let below = drawn
            .len()
            .saturating_sub(above.saturating_add(shown.len()));
        (shown, above, below)
    }

    /// What the box says of [`LINK`], where there is something for it to show.
    pub(crate) fn hint(&self) -> Option<String> {
        let first = self.codes.first()?;
        let shows = match (is_link(first), self.codes.len()) {
            (true, 1) => "the link",
            (true, _) => "each link",
            (false, _) => "it",
        };
        Some(format!("{LINK} shows {shows} alone, to copy or to scan"))
    }

    /// The link `press` asks for, as it is shown with the screen out of the way: alone on a
    /// line, so a selection takes it whole and nothing else, over its code. Pressed again it
    /// is the next one.
    pub(super) fn alone(&mut self, press: &Press) -> Option<Vec<String>> {
        if !matches!(*press, Press::Typed(LINK)) {
            return None;
        }
        let code = self.codes.get(self.next)?;
        let mut said = vec![plain(&code.text), String::new()];
        said.extend(code.label.clone());
        said.extend(code.drawn.iter().cloned());
        self.next = (self.next + 1) % self.codes.len();
        said.push(if self.codes.len() == 1 {
            BACK.to_owned()
        } else {
            format!("{BACK} Pressing {LINK} there shows the next link.")
        });
        Some(said)
    }
}

/// Said under a link shown alone.
const BACK: &str = "Any key goes back.";

/// Whether what `code` holds is a link.
fn is_link(code: &Coded) -> bool {
    code.text.contains("://")
}

/// `line` made safe for a terminal, on as many rows of this width as it needs.
fn folded(line: &str, across: usize) -> Vec<String> {
    let said = plain(line);
    if said.chars().count() <= across {
        vec![said]
    } else {
        wrapped(&said, across.max(1), Overrun::Broken)
    }
}

/// Over what an action came to: move through it, or put it away.
///
/// Beside [`moved`] rather than in the dispatch, because it is the whole of what a
/// press over a box with nothing else in it does — and a dispatch arm carrying its
/// own copy of that is one that can come to disagree with the reading beside it.
pub(super) fn came(stage: &mut Stage, mut reading: Reading, press: &Press) -> Wanted {
    if let Some(said) = reading.alone(press) {
        *stage = Stage::Came(reading);
        return Wanted::Aside(said);
    }
    if moved(&mut reading, press) {
        *stage = Stage::Came(reading);
    }
    Wanted::Nothing
}

/// Move through a reading, saying whether the press was a move at all.
///
/// A press that is not a move puts the reading away, which is how the pane of words
/// is put away too: one shape of dismissal on a screen where several boxes open.
pub(super) fn moved(reading: &mut Reading, press: &Press) -> bool {
    match *press {
        Press::Back => reading.back(),
        Press::Forward => reading.forward(),
        _ => return false,
    }
    true
}

/// An answer that is not the shape the question had.
///
/// Every command this screen sends has one shape of answer, so nothing reaches
/// this in an ordinary run. It is said rather than shown as nothing, because a
/// screen that went quiet would read as an action that never ran.
pub(super) fn unexpected() -> Vec<String> {
    vec![NOT_THE_ANSWER.to_owned()]
}

/// A failure, in the words the command line gives for the same one.
pub(super) fn complaint(problem: &Problem) -> Vec<String> {
    lines_of(&crate::exit::reported(problem, false))
}

/// A rendered answer as the rows a screen draws.
pub(super) fn lines_of(lines: &Lines) -> Vec<String> {
    lines.text().lines().map(str::to_owned).collect()
}

#[cfg(test)]
mod tests;
