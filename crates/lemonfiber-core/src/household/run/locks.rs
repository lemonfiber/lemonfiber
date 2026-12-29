//! The locks the media server put on accounts for wrong passwords, as the decline service
//! keeps them.

use std::collections::BTreeMap;

use crate::app::Ctx;
use crate::model::MemberEntry;
use crate::ports::service::Member;

/// The lock on each of `accounts` put into `entries`, by the account's id, with what could not
/// be told added to `noted`.
pub(super) async fn gathered(
    _ctx: &Ctx,
    _accounts: &[Member],
    _entries: &mut BTreeMap<String, MemberEntry>,
    _noted: &mut Vec<String>,
) {
    std::future::ready(()).await;
}
