use crate::refusing::tests::siblings::{refused_at, running};

/// A service claimed for itself, keeping its accounts in `named`.
fn claimed_itself(named: &str) -> String {
    format!("speaks      = [\"owner.claim@1\"]\naccounts_in = [\"{named}\"]\n")
}

/// What a database declares, keeping files in a mount tree of its own.
const MOUNTED: &str = "mount = [{ from = \"data\", to = \"/var/lib/database\" }]";

/// Whether the one refusal of `accounts_in` of the service `id` in `said` ends in `why`.
fn refused_for(said: &[String], id: &str, why: &str) -> bool {
    matches!(refused_at(said, id, "accounts_in").as_slice(), [one] if one.ends_with(why))
}

#[test]
fn a_service_claimed_for_itself_may_keep_its_accounts_in_a_sibling_with_a_mount() {
    let said = running(&claimed_itself("komga-db"), &[("komga-db", MOUNTED)]);
    assert!(
        refused_at(&said, "komga", "accounts_in").is_empty(),
        "{said:?}"
    );
}

#[test]
fn a_service_claimed_through_its_adapter_may_keep_its_accounts_in_a_sibling_with_a_mount() {
    let said = running(
        "speaks      = [\"owner.claim@1\"]\nfronts      = \"komga-server\"\n",
        &[
            ("komga-server", "accounts_in = [\"komga-db\"]"),
            ("komga-db", MOUNTED),
        ],
    );
    assert!(
        refused_at(&said, "komga-server", "accounts_in").is_empty(),
        "{said:?}"
    );
}

#[test]
fn a_name_that_is_no_other_service_of_the_plugin_is_refused() {
    for named in ["komga-cache", "komga"] {
        let said = running(&claimed_itself(named), &[("komga-db", MOUNTED)]);
        assert!(
            refused_for(
                &said,
                "komga",
                &format!("names {named}, which is no other service of this plugin")
            ),
            "{named}: {said:?}"
        );
    }
}

#[test]
fn a_sibling_that_declares_no_mount_is_refused() {
    let said = running(&claimed_itself("komga-db"), &[("komga-db", "")]);
    assert!(
        refused_for(
            &said,
            "komga",
            "names komga-db, which declares no mount and so has no mount tree to keep them in"
        ),
        "{said:?}"
    );
}

#[test]
fn a_service_no_speaker_of_the_claim_claims_is_refused() {
    let unclaimed = "is declared on a service no speaker of owner.claim@1 claims, so no account \
                     decides who holds it";
    for (added, siblings) in [
        (
            "accounts_in = [\"komga-db\"]\n",
            vec![("komga-db", MOUNTED)],
        ),
        (
            "speaks      = [\"owner.claim@1\"]\nfronts      = \"komga-server\"\n\
             accounts_in = [\"komga-db\"]\n",
            vec![("komga-server", ""), ("komga-db", MOUNTED)],
        ),
    ] {
        let said = running(added, &siblings);
        assert!(refused_for(&said, "komga", unclaimed), "{added}: {said:?}");
    }
}

/// What keeps another service's accounts rebuilds nothing beneath its mounts, where they lie, and
/// may rebuild what it keeps in its configuration directory.
#[test]
fn a_sibling_that_keeps_accounts_rebuilds_nothing_where_they_lie() {
    let rebuilding = format!("{MOUNTED}\nrebuilt = [\"data/cache\", \"logs\"]");

    let said = running(&claimed_itself("komga-db"), &[("komga-db", &rebuilding)]);

    let refused = refused_at(&said, "komga-db", "rebuilt");
    assert!(
        matches!(refused.as_slice(), [one]
            if one.contains("data/cache") && one.contains("where komga keeps the accounts")),
        "{said:?}"
    );
}
