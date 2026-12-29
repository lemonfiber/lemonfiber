//! What the doctor says of each service declaring egress, read from the stack and from
//! what is installed.

use lemonfiber_manifest::container::egressed::{Egress, Host, Opens};

use super::{egressed, Stack};
use crate::doctor::{Check, Verdict};
use crate::test_support::{a_context, a_placed, an_installed};

/// A plugin whose one service declares egress, with one feature it opens behind a switch.
fn declaring() -> crate::plugin::Installed {
    let mut installed = an_installed("requests", vec![a_placed("seerr", &[], Some(5055))]);
    let host = |name: &str| Host {
        host: name.to_owned(),
        read_from: vec!["server/index.ts:186".to_owned()],
    };
    for placed in &mut installed.services {
        placed.fields.egress = Some(Egress {
            hosts: vec![host("api.themoviedb.org")],
            opens: vec![Opens {
                name: "Image cache".to_owned(),
                hosts: vec![host("image.tmdb.org")],
                settings: vec!["requests:image_cache".to_owned()],
                plex_link: None,
            }],
            read_at: None,
        });
    }
    installed
}

#[tokio::test]
async fn an_installed_service_declaring_egress_is_named_with_what_it_reaches() {
    let ctx = a_context().build();
    let stacks: Vec<Stack> = ctx
        .stack
        .checked_manifest(ctx.today())
        .into_iter()
        .map(|manifest| Stack {
            manifest,
            installed: vec![declaring()],
        })
        .collect();
    for stack in &stacks {
        let findings = egressed(&ctx, stack).run().await;
        let said: Vec<String> = findings
            .iter()
            .filter_map(|finding| match &finding.verdict {
                Verdict::Pass { note } => note.clone(),
                _ => None,
            })
            .collect();
        assert!(
            said.iter().any(|note| {
                note.contains("seerr reaches api.themoviedb.org through its egress")
                    && note.contains("Image cache is closed")
            }),
            "{said:?}"
        );
    }
    assert_eq!(stacks.len(), 1, "the embedded stack parses");
}
