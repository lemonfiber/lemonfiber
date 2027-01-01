use super::{leaving, read};
use crate::plugin::{Installs, Register};
use crate::test_support::{a_context, a_plugin_act, an_installed};

/// A record holding `plugin`.
fn holding(plugin: &str) -> Register {
    let mut held = Register::empty();
    assert!(held.record(an_installed(plugin, Vec::new())).is_ok());
    held
}

/// Each plugin `register` holds, where there is one.
fn plugins(register: Option<Register>) -> Option<Vec<String>> {
    register.map(|held| {
        let mut names: Vec<String> = held
            .installed()
            .iter()
            .map(|one| one.plugin.clone())
            .collect();
        names.sort();
        names
    })
}

/// An install only read leaves the record with its plugin beside what it held, and one that
/// landed is no reading.
#[test]
fn a_read_install_leaves_the_record_with_it_and_a_landed_one_reads_nothing() {
    assert_eq!(
        plugins(leaving(holding("kiosk"), &a_plugin_act("kavita", false))),
        Some(vec!["kavita".to_owned(), "kiosk".to_owned()])
    );
    assert_eq!(
        plugins(leaving(holding("kiosk"), &a_plugin_act("kavita", true))),
        None
    );
    assert_eq!(
        plugins(leaving(holding("kiosk"), &Installs::default())),
        None
    );
}

/// An answer that reads no act is left as it is.
#[tokio::test]
async fn an_answer_that_reads_no_act_is_left_as_it_is() {
    let ctx = a_context().build();
    let read = read(&ctx, Installs::default()).await;
    assert_eq!(read.watched, None);
}
