//! Areas the operator has told lemonfiber to leave alone.
//!
//! An experienced operator who wants to keep one part of the stack by hand should be
//! able to say so and be obeyed, rather than fight the same file back into shape after
//! every run. Three mechanisms already infer something like it — a value with no
//! baseline is observed rather than written over, a drifted value can be adopted so
//! lemonfiber stops pushing its own default, and a doctor check can be accepted so it
//! stops being reported — and none of them is this one. All three are per-field, and
//! all three are reachable only for values lemonfiber already wires. None can cover a
//! compose file, a directory of configuration, or a whole service.
//!
//! This is the declaration itself: a list of names, each with the reason somebody gave
//! for writing it down. It is kept in the settings file, beside the register of admin
//! services deliberately exposed, and for the same reasons — it is a decision, it
//! travels with the configuration it is about, a backup that takes one takes the other,
//! and its whole worth is that a person can read it back in a year.
//!
//! # What a name covers
//!
//! One rule, so there is one thing to learn: a name covers the thing it spells, and
//! anything beneath it separated by a slash. `sonarr` covers the service. `config` and
//! `config/recyclarr` both cover `config/recyclarr/recyclarr.yml`. `DATA_ROOT` covers
//! that setting. Nothing is inferred from the shape of a name — a name is not parsed to
//! decide whether it is a service or a path, because a fork may name a service
//! `config`, and a rule that guessed would be wrong in whichever direction nobody chose.
//!
//! # What it stops, and what it does not
//!
//! **This is the honest half, and it has to be read before anybody relies on it.** A
//! declaration stops lemonfiber writing on its own account:
//!
//! - a materialised stack file beneath a declared name is not written, on any run;
//! - a service with a declared name is written by nothing lemonfiber does on its own
//!   account, neither at the service itself nor through an adapter in front of it, and is
//!   reported as observed rather than wired;
//! - a setting with a declared name is refused by `config set`, with the reason the
//!   operator gave;
//! - a repair that would write a declared area is refused, confirmed or not, with this as
//!   the reason.
//!
//! It does **not** stop what the operator asks for by name: a title fetched, a member
//! invited, a credential replaced, a change of lemonfiber's put back. Each is their act,
//! and lemonfiber only carries it out.
//!
//! # What makes an entry a declaration, and why the bar is lower here
//!
//! A name and a reason, and the reason has only to be there. The register of
//! deliberately exposed services beside this asks for four words, and the asymmetry is
//! deliberate: that one *silences a warning*, so an entry too thin to be a decision
//! must not count, and the cost of dropping it is that the warning goes on being
//! reported. This one *stops lemonfiber writing*, so an entry that is dropped is an
//! operator who wrote something down, watched their file be rewritten anyway, and has
//! nothing anywhere telling them their sentence was too short. Being misled about what
//! is protected is the failure this mechanism must not have, and it is worth a weaker
//! record to avoid.
//!
//! An entry with no `=` at all declares nothing, and that is the one silence left. It
//! is a syntax error rather than a judgement about somebody's wording, and it reads as
//! one where the setting is shown back to them.

/// Why lemonfiber leaves an area alone, as every write it does not make says it.
pub(crate) const UNWRITTEN: &str = "you declared this unmanaged, so lemonfiber does not write it";

/// Every area declared unmanaged, as pairs of name and reason.
///
/// Parsed out of the settings file's one line, the way the exposed register is: pairs
/// of `name=reason`, comma-separated. Both halves have to be there and neither may be
/// blank; how good the reason is is not judged here, for the reason written at the top
/// of this module.
#[must_use]
pub fn parse(written: &str) -> Vec<(String, String)> {
    written
        .split(',')
        .filter_map(|entry| entry.split_once('='))
        .map(|(area, why)| (area.trim().to_owned(), why.trim().to_owned()))
        .filter(|(area, why)| !area.is_empty() && !why.is_empty())
        .collect()
}

/// The reason this thing is unmanaged, where it is — the declaration that covers it.
///
/// The reason rather than a yes-or-no, because every caller that has to stop also has
/// to say why it stopped, and "the operator said so" without their words is the half of
/// the answer nobody can act on.
///
/// The first declaration that covers it, where more than one does. Two entries covering
/// one thing is an operator writing the same decision twice rather than two decisions,
/// and picking the narrower would be inventing a precedence nobody asked for.
#[must_use]
pub fn covering<'a>(declared: &'a [(String, String)], what: &str) -> Option<&'a str> {
    declared
        .iter()
        .find(|(area, _)| beneath(area, what))
        .map(|(_, why)| why.as_str())
}

/// Whether anything declared covers this.
#[must_use]
pub fn covers(declared: &[(String, String)], what: &str) -> bool {
    covering(declared, what).is_some()
}

/// What a thing a declaration covers is, read off where it was found.
///
/// Never off its name, since a stack may name a service `config`: one area can cover a
/// service, a file and a setting at once, each listed as what it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum CoveredKind {
    /// A service the stack runs, which is not seeded and is observed rather than wired.
    Service,
    /// A file lemonfiber writes, which is not written on any run.
    Path,
    /// A setting, which `config set` refuses with the operator's reason.
    Setting,
}

/// Each of `things` that `area` covers, in their order.
pub fn covered<'a>(
    area: &'a str,
    things: &'a [(CoveredKind, String)],
) -> impl Iterator<Item = &'a (CoveredKind, String)> {
    things.iter().filter(move |(_, what)| beneath(area, what))
}

/// Whether `what` is the declared area, or sits beneath it.
///
/// Beneath means separated by a slash, which is what keeps `config` from covering
/// `configuration.yml`: a name that merely starts with another name is a different name,
/// and a declaration that swallowed its neighbours would stop lemonfiber maintaining
/// files nobody said anything about.
fn beneath(area: &str, what: &str) -> bool {
    what == area
        || what
            .strip_prefix(area)
            .is_some_and(|rest| rest.starts_with('/'))
}

#[cfg(test)]
mod tests;
