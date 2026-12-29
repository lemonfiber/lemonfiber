//! A restore first keeps what it replaces, so what worked before it can be put back.

use lemonfiber_core::backup::run::backup;

use crate::laid_out::{write, Machine};

/// What was there before the restore goes back with the backup it made first, and that backup is
/// kept though others are pruned; the archive restored from is there still.
#[tokio::test]
async fn what_a_restore_replaced_goes_back_with_the_backup_it_made_first() {
    for service in [Some("sonarr"), None] {
        let machine = Machine::laid_out("restore-keeps", false);
        let archive = machine.taken(service).await.path;
        write(&machine.project.join("config/sonarr/config.xml"), "today");

        let done = machine.put_back(&archive).await;

        assert_eq!(
            machine.read("config/sonarr/config.xml").as_deref(),
            Some("sonarr")
        );
        assert!(!done.nothing_leads_back);
        let Some(first) = done.kept_first else {
            unreachable!("there was something to keep")
        };
        assert!(first.is_protected);
        assert!(first.puts_back.contains(&first.path), "{}", first.puts_back);
        assert!(archive.exists(), "the archive restored from stays");

        let mut machine = machine;
        for seconds in 1..=7 {
            machine = machine.later(seconds);
            assert!(backup(&machine.ctx, service.map(str::to_owned))
                .await
                .is_ok());
        }
        let first = std::path::PathBuf::from(first.path);
        assert!(first.exists(), "it is not pruned before that is healthy");

        let back = machine.put_back(&first).await;
        assert_eq!(
            machine.read("config/sonarr/config.xml").as_deref(),
            Some("today")
        );
        assert!(back.kept_first.is_some_and(|second| !second.is_protected));
    }
}
