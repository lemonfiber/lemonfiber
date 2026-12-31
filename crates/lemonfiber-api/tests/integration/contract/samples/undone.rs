//! What undoing a change answers with.

/// An undo of an update of a plugin, with a setting put back beside it.
pub(super) fn an_undo() -> lemonfiber_core::repair::run::Reversal {
    lemonfiber_core::repair::run::Reversal {
        reversed: vec![lemonfiber_core::journal::Undo {
            target: "qbittorrent".to_owned(),
            action: lemonfiber_core::journal::Action::Restore {
                key: "QBITTORRENT_PORT".to_owned(),
                value: Some("8080".to_owned()),
                wrote: "6881".to_owned(),
            },
        }],
        left: Vec::new(),
        noted: Vec::new(),
        update: Some(lemonfiber_core::model::UndoneUpdate {
            plugin: "navidrome".to_owned(),
            from: "0.20.0".to_owned(),
            to: "0.19.2".to_owned(),
            services: vec![lemonfiber_core::model::UndoneService {
                service: "navidrome".to_owned(),
                goes_back_to: Some(lemonfiber_core::instant::Instant::from_seconds(
                    1_709_287_200,
                )),
                accounts: false,
            }],
        }),
        rehearsed: false,
        ended: Vec::new(),
        given: Vec::new(),
        deletes: Vec::new(),
        offer: None,
        unsettled: Vec::new(),
        watched: None,
    }
}
