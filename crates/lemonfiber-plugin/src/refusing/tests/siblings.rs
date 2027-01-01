//! The fixture beside further services of its plugin.

use super::{said, with};

/// A sibling of the fixture's service, `id`, with `added` in its table.
fn sibling(id: &str, added: &str) -> String {
    format!(
        "[[service]]\nid          = \"{id}\"\nname        = \"Kiosk {id}\"\n\
         image       = \"docker.io/example/kiosk\"\n\
         digest      = \"sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945\"\n\
         tag         = \"1.11.0\"\ncriticality = \"important\"\n{added}\n"
    )
}

/// What the fixture says where its service declares `added` and its plugin also runs
/// `siblings`, each a sibling's id and what its table adds.
pub(crate) fn running(added: &str, siblings: &[(&str, &str)]) -> Vec<String> {
    let siblings: String = siblings
        .iter()
        .map(|(id, added)| sibling(id, added))
        .collect();
    said(&with(added).replace("[[claim]]\n", &format!("{siblings}[[claim]]\n")))
}

/// The refusals of `field` of the service `id`.
pub(crate) fn refused_at<'a>(said: &'a [String], id: &str, field: &str) -> Vec<&'a String> {
    let at = format!("service {id}.{field}:");
    said.iter().filter(|one| one.contains(&at)).collect()
}
