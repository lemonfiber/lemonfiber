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
    let said = running(&claimed_itself("kiosk-db"), &[("kiosk-db", MOUNTED)]);
    assert!(
        refused_at(&said, "kiosk", "accounts_in").is_empty(),
        "{said:?}"
    );
}

#[test]
fn a_service_claimed_through_its_adapter_may_keep_its_accounts_in_a_sibling_with_a_mount() {
    let said = running(
        "speaks      = [\"owner.claim@1\"]\nfronts      = \"kiosk-server\"\n",
        &[
            ("kiosk-server", "accounts_in = [\"kiosk-db\"]"),
            ("kiosk-db", MOUNTED),
        ],
    );
    assert!(
        refused_at(&said, "kiosk-server", "accounts_in").is_empty(),
        "{said:?}"
    );
}

#[test]
fn a_name_that_is_no_other_service_of_the_plugin_is_refused() {
    for named in ["kiosk-cache", "kiosk"] {
        let said = running(&claimed_itself(named), &[("kiosk-db", MOUNTED)]);
        assert!(
            refused_for(
                &said,
                "kiosk",
                &format!("names {named}, which is no other service of this plugin")
            ),
            "{named}: {said:?}"
        );
    }
}

#[test]
fn a_sibling_that_declares_no_mount_is_refused() {
    let said = running(&claimed_itself("kiosk-db"), &[("kiosk-db", "")]);
    assert!(
        refused_for(
            &said,
            "kiosk",
            "names kiosk-db, which declares no mount and so has no mount tree to keep them in"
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
            "accounts_in = [\"kiosk-db\"]\n",
            vec![("kiosk-db", MOUNTED)],
        ),
        (
            "speaks      = [\"owner.claim@1\"]\nfronts      = \"kiosk-server\"\n\
             accounts_in = [\"kiosk-db\"]\n",
            vec![("kiosk-server", ""), ("kiosk-db", MOUNTED)],
        ),
    ] {
        let said = running(added, &siblings);
        assert!(refused_for(&said, "kiosk", unclaimed), "{added}: {said:?}");
    }
}

#[test]
fn a_source_whose_accounts_a_host_outside_holds_names_one_it_reaches() {
    let said = |speaks: &str, host: &str, reaches: &str| {
        running(
            &format!(
                "speaks      = [\"{speaks}\"]\naccounts_at = \"{host}\"\nreaches     = \"{reaches}\"\n"
            ),
            &[],
        )
    };
    let source = "identity.source@1";

    for reaches in ["accounts.example", "metadata, accounts.example"] {
        let said = said(source, "accounts.example", reaches);
        assert!(
            refused_at(&said, "kiosk", "accounts_at").is_empty(),
            "{said:?}"
        );
    }
    for (speaks, host, reaches, why) in [
        (
            "media.serve@1",
            "accounts.example",
            "accounts.example",
            "so it answers for no account",
        ),
        (source, "accounts", "accounts", "which is not a DNS name"),
        (
            source,
            "accounts.example",
            "my.accounts.example",
            "which is not in what the service reaches",
        ),
    ] {
        let said = said(speaks, host, reaches);
        assert!(
            matches!(refused_at(&said, "kiosk", "accounts_at").as_slice(), [one] if one.ends_with(why)),
            "{said:?}"
        );
    }
}
