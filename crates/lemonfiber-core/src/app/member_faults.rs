//! A fault of the stack a household member met, told to whoever runs the house: one
//! condition for each operation, raised under the code the member was answered with and
//! cleared by their next call of it that succeeds.

use crate::condition::Fault;
use crate::error::{Code, Remedy, Severity};

use super::Ctx;

/// What kind of condition a member meeting a fault of the stack raises.
pub const KIND: &str = "served.member-fault";

/// What a member meeting a fault costs the operator.
const MEANING: &str = "a household member was told it is not working right now and that you \
                       have been told, and it goes on failing for them until it is fixed";

/// What the operator does about it.
const REMEDY: &str = "See what is failing";

/// The command that says so.
const DIAGNOSED: &str = "lemonfiber doctor";

/// The check a member's calls of `operation` are observed under.
#[must_use]
pub fn check(operation: &str) -> String {
    format!("{KIND}.{operation}")
}

/// How a household member's call of one operation went.
pub struct MemberCall<'a> {
    /// The operation, as the surface routes it.
    pub operation: &'a str,
    /// The code of the fault of the stack it met; none where it succeeded.
    pub met: Option<Code>,
}

impl MemberCall<'_> {
    /// Put this call into the conditions: raised where it met a fault of the stack,
    /// cleared where it succeeded, and written only where that changed what the store
    /// holds.
    pub fn observed(&self, ctx: &Ctx) {
        if ctx.dry_run {
            return;
        }
        let operation = self.operation;
        let fault = self.met.map(|code| {
            Fault::new(
                KIND,
                Severity::Warning,
                &format!("A household member's {operation} failed with {code}"),
                MEANING,
                Remedy::new(REMEDY).with_detail(DIAGNOSED),
            )
        });
        let mut conditions = super::conditions::load(ctx);
        let found = conditions.clone();
        conditions.observe(&check(operation), fault.as_ref(), ctx.stamp());
        if conditions != found {
            super::conditions::save(ctx, &conditions);
        }
    }
}

#[cfg(test)]
mod tests;
