//! Which parts a choice of filler takes out of their form.

use super::{service, stack, written, Chosen};
use crate::wiring::replaced;

/// A stack where `asker` asks one media server of the two the stack and a plugin bring.
fn two_servers() -> Option<lemonfiber_manifest::Manifest> {
    written(&format!(
        "{}{}\n[[wiring]]\nby = \"asker\"\nasks = \"media.serve\"\n",
        service("asker", ""),
        serving("jelly", "\"media.serve\"")
    ))
}

/// A service declaring what it provides, serving films.
fn serving(id: &str, provides: &str) -> String {
    format!("{}media_types = [\"movies\"]\n", service(id, provides))
}

/// A plugin bringing a media server behind its adapter.
fn a_fronted_server() -> crate::plugin::Installed {
    let mut adapter = crate::test_support::a_placed("server-adapter", &["media.serve"], Some(8080));
    adapter.speaks = vec!["media.serve@1".to_owned()];
    adapter.fronts = Some("server".to_owned());
    let mut upstream = crate::test_support::a_placed("server", &[], Some(8096));
    upstream.media_types = vec!["movies".to_owned()];
    crate::test_support::an_installed("serving", vec![adapter, upstream])
}

fn out(
    manifest: Option<lemonfiber_manifest::Manifest>,
    installed: &[crate::plugin::Installed],
    chosen: &str,
) -> Option<Vec<String>> {
    manifest.map(|manifest| replaced(&manifest, installed, &Chosen::read(Some(chosen))))
}

#[test]
fn nothing_chosen_takes_nothing_out_of_its_form() {
    assert_eq!(
        stack().map(|manifest| replaced(&manifest, &[], &Chosen::default())),
        Some(Vec::new())
    );
}

#[test]
fn a_part_a_choice_passed_over_and_that_fills_nothing_else_is_taken_out() {
    assert_eq!(
        out(stack(), &[], "indexer.search=nzbhydra2"),
        Some(vec!["prowlarr".to_owned()])
    );
}

#[test]
fn a_part_a_choice_passed_over_for_one_link_and_another_still_reaches_stays_in_its_form() {
    let (manifest, installed) = super::narrowed_beside_unnarrowed();
    assert_eq!(
        out(manifest, &installed, "media.serve=server"),
        Some(Vec::new())
    );
}

#[test]
fn a_part_still_filling_another_ask_stays_in_its_form() {
    let manifest = written(&format!(
        "{}{}{}\n[[wiring]]\nby = \"asker\"\nasks = \"media.serve\"\n\
         \n[[wiring]]\nby = \"asker\"\nasks = \"identity.source\"\n",
        service("asker", ""),
        serving("both", "\"media.serve\", \"identity.source\""),
        serving("other", "\"media.serve\"")
    ));
    assert_eq!(out(manifest, &[], "media.serve=other"), Some(Vec::new()));
}

#[test]
fn an_adapter_passed_over_takes_the_upstream_it_fronts_out_with_it() {
    let installed = [a_fronted_server()];
    assert_eq!(
        out(two_servers(), &installed, "media.serve=jelly"),
        Some(vec!["server-adapter".to_owned(), "server".to_owned()])
    );
    assert_eq!(
        out(two_servers(), &installed, "media.serve=server-adapter"),
        Some(vec!["jelly".to_owned()])
    );
}

#[test]
fn a_declined_capability_takes_every_part_claiming_it_out_of_its_form() {
    let declined = Chosen::default().declining("media.serve");
    assert_eq!(
        two_servers().map(|manifest| replaced(&manifest, &[], &declined)),
        Some(vec!["jelly".to_owned()])
    );
    let installed = [a_fronted_server()];
    assert_eq!(
        two_servers().map(|manifest| replaced(&manifest, &installed, &declined)),
        Some(vec![
            "jelly".to_owned(),
            "server-adapter".to_owned(),
            "server".to_owned()
        ])
    );
}
