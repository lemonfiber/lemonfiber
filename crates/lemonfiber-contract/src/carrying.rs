//! The operations a secret crosses in: a password, a key, a token, a code, or an address or a
//! record that may hold one.
//!
//! An upstream may repeat what it was sent, escaped, encoded or cut short, so of such an
//! operation nothing the upstream said is passed on. A refusal of one holds words of the
//! adapter's own and says so ([`Refusal::in_its_own_words`](crate::Refusal::in_its_own_words)),
//! and the core leaves out the words of one that does not.

/// Each operation a secret crosses in, by its capability: one it is asked with, one it answers,
/// or one the adapter holds and hands its upstream for it.
pub const CARRYING: &[(&str, &str)] = &[
    ("archive.extract", "watch"),
    ("dashboard.show", "apply"),
    ("download.usenet", "set_provider"),
    ("identity.source", "create_admin"),
    ("identity.source", "invite"),
    ("identity.source", "replace_admin_password"),
    ("identity.source", "reset"),
    ("identity.source", "signed_by_code"),
    ("identity.source", "standing"),
    ("identity.source", "whoever"),
    ("indexer.proxy", "solve"),
    ("indexer.pull", "add_aggregator"),
    ("indexer.search", "add_aggregator"),
    ("indexer.search", "add_indexer"),
    ("indexer.search", "register_application"),
    ("indexer.search", "rekey_application"),
    ("indexer.source", "torznab"),
    ("invite.decline", "apply_invitations"),
    ("invite.decline", "claim"),
    ("invite.decline", "hold"),
    ("library.curate", "carry"),
    ("library.curate", "events"),
    ("library.curate", "grab"),
    ("library.curate", "matched"),
    ("library.curate", "records"),
    ("library.curate", "register_download_client"),
    ("library.curate", "set_client_field"),
    ("library.curate", "update_download_client"),
    ("media.serve", "answers_to"),
    ("media.serve", "approve_code"),
    ("media.serve", "events"),
    ("media.serve", "mint"),
    ("media.serve", "revoke"),
    ("media.serve", "signed_in"),
    ("metrics.render", "provision"),
    ("owner.claim", "claim"),
    ("quality.sync", "apply"),
    ("quality.sync", "edited"),
    ("quality.sync", "intended"),
    ("quality.sync", "reapply"),
    ("release.announce", "replay"),
    ("release.announce", "use_destinations"),
    ("request.gate", "admit"),
    ("request.gate", "admit_tokens"),
    ("request.intake", "add_fulfilment_target"),
    ("request.intake", "configure_identity"),
    ("request.intake", "establish"),
    ("request.intake", "follow_arrivals"),
    ("request.intake", "fulfilment_target_filing"),
    ("request.intake", "link_media_server"),
    ("request.intake", "move_fulfilment_target"),
    ("request.intake", "owner_due"),
    ("request.intake", "refile_fulfilment_target"),
    ("request.intake", "test_fulfilment_target"),
    ("status.watch", "provision"),
    ("status.watch", "provision_all"),
    ("stream.guard", "guard"),
    ("subtitles.fetch", "watch"),
    ("torrent.crossseed", "use_client"),
    ("torrent.crossseed", "use_indexers"),
];

/// Whether a secret crosses in `operation` of `capability`.
#[must_use]
pub fn carries_a_secret(capability: &str, operation: &str) -> bool {
    CARRYING.contains(&(capability, operation))
}

#[cfg(test)]
mod tests;
