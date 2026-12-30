//! The one place this binary reads from a person.
//!
//! A file of its own, and a very small one, because it is the part of asking a
//! question that no test can stand in for: a real terminal, real standard input,
//! and the terminal's echo suppressed for a secret. Everything about *what* to
//! ask and what an answer means is in [`crate::prompt`], where it can be proven
//! against a script; what is here is the wire to the human, and nothing else.

use std::io::IsTerminal as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::prompt::Prompt;
use lemonfiber_core::platform::Environment;

use crate::prompt::{Answers, Terminal};
use crate::setup::Surface;

/// Whether somebody is being waited for at this keyboard.
static WAITING: AtomicBool = AtomicBool::new(false);

/// Whether this process is waiting for somebody at its keyboard, which holds the thread that
/// would otherwise hear that it is to end.
pub(crate) fn waiting() -> bool {
    WAITING.load(Ordering::Acquire)
}

/// What `read` answers, waited for at this keyboard.
fn waited<T>(read: impl FnOnce() -> T) -> T {
    WAITING.store(true, Ordering::Release);
    let said = read();
    WAITING.store(false, Ordering::Release);
    said
}

/// Answers typed by whoever is running this.
pub(crate) struct Keyboard;

impl Answers for Keyboard {
    fn ask(&self, question: &str) -> String {
        crate::say::asked(&format!("{question} "));
        let mut line = String::new();
        let _ = waited(|| std::io::stdin().read_line(&mut line));
        line.trim().to_owned()
    }

    /// Read a secret without echoing it, its surrounding whitespace trimmed.
    ///
    /// A password shown as it is typed reaches scrollback and any shoulder or
    /// screen recording, so it is read with the terminal's echo suppressed. The
    /// trim is the same the other fields get: a pasted key's stray newline is the
    /// common error, and removing it serves the operator.
    fn secret(&self, prompt: &str) -> String {
        // Written by the password crate rather than by the funnel, so the folding the
        // funnel would have done is done to the text before handing it over.
        let prompt = crate::say::rendered(&format!("{prompt} "));
        waited(|| rpassword::prompt_password(prompt))
            .unwrap_or_default()
            .trim()
            .to_owned()
    }
}

/// A secret's value, named `secret`: asked for without being shown where a terminal is
/// there to answer, and otherwise one line read from standard input, its line ending
/// taken off. Never an argument, so it never reaches a shell's history.
pub(crate) fn entered(secret: &str) -> String {
    if std::io::stdin().is_terminal() {
        return Answers::secret(&Keyboard, &format!("The value of {secret}:"));
    }
    let mut given = String::new();
    let _ = waited(|| std::io::Read::read_to_string(&mut std::io::stdin(), &mut given));
    let line = given.strip_suffix('\n').unwrap_or(&given);
    line.strip_suffix('\r').unwrap_or(line).to_owned()
}

/// An act asks the operator through the same keyboard, and only where a terminal is
/// there to answer.
impl lemonfiber_core::ports::asking::Asking for Keyboard {
    fn present(&self) -> bool {
        std::io::stdin().is_terminal()
    }

    fn ask(&self, question: &str) -> String {
        Answers::ask(self, question)
    }

    fn secret(&self, question: &str) -> String {
        Answers::secret(self, question)
    }
}

/// The terminal setup holds its conversation across.
///
/// Here for the same reason [`Keyboard`] is: whether someone is present, what they
/// typed, and what does the asking are the three ways setup reaches a person, and
/// each of them is a thing no test can be.
pub(crate) struct Console;

impl Surface for Console {
    fn interactive(&self) -> bool {
        std::io::stdin().is_terminal() && !crate::say::for_a_parser()
    }

    fn drawable(&self) -> bool {
        std::io::stdout().is_terminal()
    }

    fn line(&self, prompt: &str) -> String {
        Keyboard.ask(prompt)
    }

    fn asking(&self, environment: Environment, default_data: PathBuf) -> Box<dyn Prompt> {
        Box::new(Terminal::new(environment, default_data))
    }
}
