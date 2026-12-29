//! A first start of the adapter alone: the part it fronts already runs, and only the
//! adapter waited for what the operator gives.

use super::{answering, asked_at, claiming_from, entered, CLAIM, PLUGIN};
use crate::error::codes::life::UNCLAIMED_STOPPED;

/// The answering plugin with its key the adapter's rather than the part's, the adapter
/// started with nothing: the part runs whatever is entered, and the adapter waits for
/// the key.
fn the_adapter_waits() -> String {
    PLUGIN
        .replace(
            "config_path = \"/config\"\n\n[service.env]\nPRIVATE_KEY = { secret = \"private-key\" }\n",
            "config_path = \"/config\"\n",
        )
        .replace(
            "with        = \"answering\"\n",
            "",
        )
        .replace(
            "upstream    = { password = { secret = \"admin-password\" } }\n",
            "upstream    = { password = { secret = \"admin-password\" } }\n\n[service.env]\nPRIVATE_KEY = { secret = \"private-key\" }\n",
        )
        .replace(
            "id            = \"private-key\"\nof            = \"answering\"\n",
            "id            = \"private-key\"\nof            = \"answering-adapter\"\n",
        )
}

#[tokio::test(start_paused = true)]
async fn a_first_started_adapter_asks_the_claim_of_the_part_it_fronts_and_stops_it_still_open() {
    let plugin = the_adapter_waits();
    assert!(plugin.contains("of            = \"answering-adapter\""));
    assert!(!plugin.contains("with        = \"answering\""));
    let http = answering(&["open"], &["open"]);
    let machine = claiming_from("adapter-alone", http.clone(), &plugin);

    let refused = entered(&machine).await.err();

    assert_eq!(
        refused.as_ref().map(|problem| problem.code),
        Some(UNCLAIMED_STOPPED)
    );
    assert_eq!(asked_at(&http, CLAIM), 1);
    let stops: Vec<Vec<String>> = machine
        .runner
        .seen()
        .into_iter()
        .filter(|argv| argv.iter().any(|word| word == "stop"))
        .collect();
    assert!(
        stops
            .iter()
            .any(|argv| argv.iter().any(|word| word == "answering")),
        "{stops:?}"
    );
}
