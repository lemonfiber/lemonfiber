//! How each account is got in to, from what the decline service says somebody chose and what
//! is on record.

use std::collections::BTreeMap;

use crate::app::Ctx;
use crate::model::MemberEntry;
use crate::ports::service::{Household, Member};

/// How each of `accounts` is got in to, by the account's id, with what could not be told
/// added to `noted`. An account that is not among them could not be told.
pub(super) async fn gathered(
    _ctx: &Ctx,
    _server: &dyn Household,
    _accounts: &[Member],
    _noted: &mut Vec<String>,
) -> BTreeMap<String, MemberEntry> {
    std::future::ready(BTreeMap::new()).await
}
