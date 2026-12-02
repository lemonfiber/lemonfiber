//! Every place lemonfiber keeps something, each said in the operator's words.

use super::Entry;

mod chosen;
mod recorded;
mod remade;

/// Everything lemonfiber keeps: what an operator answered first, then what can be
/// made again.
const EVERY: &[&[Entry]] = &[chosen::CHOSEN, recorded::RECORDED, remade::REMADE];

/// Every place lemonfiber keeps something, in the order it is disclosed.
pub fn every() -> impl Iterator<Item = &'static Entry> {
    EVERY.iter().copied().flatten()
}
