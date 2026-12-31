//! What a service is asked over: the contracts it speaks, the fields it takes and the operations
//! its plugin states that it offers.

use super::Filler;

/// Something a contract carries only from a minor on: a field, or what a field may hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Field {
    /// The capability whose contract holds it.
    pub capability: &'static str,
    /// The contract's major.
    pub major: u32,
    /// The minor it was added at.
    pub since: u32,
}

impl Filler {
    /// Whether it is asked over `capability`'s contract at `major`.
    #[must_use]
    pub fn contracted(&self, capability: &str, major: u32) -> bool {
        lemonfiber_contract::speaks(&self.contracts, capability, major)
    }

    /// The minor it declares for `capability` at `major`, `0` where it names none; none
    /// where it is not asked over that contract.
    fn declares(&self, capability: &str, major: u32) -> Option<u32> {
        lemonfiber_contract::declared_minor(&self.contracts, capability, major)
    }

    /// Whether it takes `field`: it is asked over that contract, and declares a minor that
    /// holds it.
    #[must_use]
    pub fn takes(&self, field: &Field) -> bool {
        self.declares(field.capability, field.major)
            .is_some_and(|minor| minor >= field.since)
    }

    /// Whether it is asked over the contract of `field` at a minor from before it.
    #[must_use]
    pub fn predates(&self, field: &Field) -> bool {
        self.contracted(field.capability, field.major) && !self.takes(field)
    }

    /// Whether its plugin states that it offers `operation`. One that states nothing offers
    /// nothing, whatever minor it declares.
    #[must_use]
    pub fn offers(&self, operation: &lemonfiber_contract::Named) -> bool {
        self.stated
            .get(&lemonfiber_contract::spoken(
                operation.capability,
                operation.major,
            ))
            .is_some_and(|offered| offered.operations.contains(operation.operation))
    }

    /// Whether it is asked over contracts and its plugin does not state what it offers of them,
    /// which an update of the plugin brings.
    #[must_use]
    pub fn states_nothing(&self) -> bool {
        !self.contracts.is_empty() && self.stated.is_empty()
    }

    /// Whether an update of its plugin may bring `operation`, which it does not offer: where its
    /// plugin states nothing, or declares a minor from before the operation.
    #[must_use]
    pub fn may_gain(&self, operation: &lemonfiber_contract::Named) -> bool {
        self.states_nothing()
            || self
                .declares(operation.capability, operation.major)
                .is_none_or(|minor| minor < operation.since)
    }

    /// The command that updates the plugin that brought it.
    #[must_use]
    pub fn updating(&self) -> String {
        crate::plugin::update_command(self.brought_by().unwrap_or(&self.id))
    }

    /// Why `operation` is not asked of it, which does not offer it.
    #[must_use]
    pub fn unoffered(&self, operation: &lemonfiber_contract::Named) -> String {
        if self.states_nothing() {
            format!(
                "{}'s plugin does not say what it offers, so whether it offers {operation} is not \
                 known until {} has updated it",
                self.name,
                self.updating()
            )
        } else {
            format!("{} does not offer {operation}", self.name)
        }
    }
}
