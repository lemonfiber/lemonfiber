//! An install of a part somebody else holds whose accounts are kept beside it.

use super::*;

/// The claiming manifest, the part it claims keeping its accounts in a database beside it.
fn keeping() -> String {
    claiming()
        .replacen(
            "takes_data  = true\n",
            "takes_data  = true\naccounts_in = [\"komga-db\"]\n",
            1,
        )
        .replace(
            "\n[[proof]]",
            r#"
[[service]]
id          = "komga-db"
name        = "Komga database"
image       = "example.invalid/komga-db"
digest      = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
tag         = "1.0.0"
criticality = "optional"
mount       = [{ from = "data", to = "/var/lib/komga" }]

[[proof]]"#,
        )
}

#[tokio::test]
async fn an_install_of_a_part_somebody_else_holds_names_the_part_and_where_its_accounts_are() {
    let name = "claimed-theirs-kept";
    let ctx = claimed_as(
        name,
        lemonfiber_fixtures::http::Answer::reply(200, "\"theirs\""),
    );

    let said = verdicts(installing(&ctx, &source(name, &keeping())).await);

    let stack = crate::app::project::directory(&ctx).unwrap_or_default();
    let kept = crate::plugin::mount_tree(&stack, "komga-db");
    let freed = format!(
        "Only a Komga holding no account can be claimed. If that was not you, remove komga, \
         delete {},",
        kept.display()
    );
    assert!(
        matches!(said.last(), Some(Some(Verdict::Failed { faults }))
            if faults.iter().any(|one| one.contains(&freed))),
        "{said:?}"
    );
}
