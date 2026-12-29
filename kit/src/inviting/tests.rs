use std::sync::Mutex as Held;

use async_trait::async_trait;
use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_ports::service::{Access, Failure, Member};
use lemonfiber_ports::Instant;

use super::{Inviting, Making, NOTE_FILE};

const PASSWORD: &str = "a-password-of-its-own";

/// Where a server here stops answering.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Cut {
    Nowhere,
    /// The account is made and the answer is lost.
    Making,
    /// The account is made and answered, and its password is refused.
    Finishing,
    /// As at finishing, and nothing answers after it.
    FinishingForGood,
}

/// A server keeping its accounts in memory.
struct Kept {
    accounts: Held<Vec<Member>>,
    passwords: Held<Vec<(String, String)>>,
    cut: Held<Cut>,
    dark: Held<bool>,
}

fn member(id: &str, name: &str) -> Member {
    Member {
        id: id.to_owned(),
        name: name.to_owned(),
        ..Member::default()
    }
}

impl Kept {
    fn cut(at: Cut) -> Self {
        Self {
            accounts: Held::new(vec![member("owner-id", "Owner")]),
            passwords: Held::default(),
            cut: Held::new(at),
            dark: Held::new(false),
        }
    }

    fn held(&self) -> Vec<Member> {
        self.accounts
            .lock()
            .map(|held| held.clone())
            .unwrap_or_default()
    }

    fn named(&self, name: &str) -> Option<Member> {
        self.held().into_iter().find(|one| one.name == name)
    }

    fn changed(&self, id: &str, change: impl Fn(&mut Member)) {
        if let Ok(mut held) = self.accounts.lock() {
            held.iter_mut().filter(|one| one.id == id).for_each(change);
        }
    }

    fn cuts(&self, at: Cut) -> bool {
        self.cut.lock().is_ok_and(|cut| *cut == at)
    }

    fn set(&self, at: Cut, dark: bool) {
        if let (Ok(mut cut), Ok(mut darkened)) = (self.cut.lock(), self.dark.lock()) {
            *cut = at;
            *darkened = dark;
        }
    }

    fn answering(&self) -> Result<(), Failure> {
        if self.dark.lock().is_ok_and(|dark| *dark) {
            return Err(gone());
        }
        Ok(())
    }
}

fn gone() -> Failure {
    Failure::Unavailable {
        service: "kept".to_owned(),
    }
}

#[async_trait]
impl Making for Kept {
    fn service(&self) -> &'static str {
        "kept"
    }

    async fn accounts(&self) -> Result<Vec<Member>, Failure> {
        self.answering()?;
        Ok(self.held())
    }

    async fn made(&self, name: &str, _password: &str) -> Result<Member, Failure> {
        self.answering()?;
        let made = member(&format!("{name}-id"), name);
        if let Ok(mut held) = self.accounts.lock() {
            held.push(made.clone());
        }
        if self.cuts(Cut::Making) {
            return Err(gone());
        }
        Ok(made)
    }

    async fn finished(&self, id: &str, password: &str) -> Result<(), Failure> {
        if self.cuts(Cut::FinishingForGood) {
            self.set(Cut::FinishingForGood, true);
        }
        if self.cuts(Cut::Finishing) || self.cuts(Cut::FinishingForGood) {
            return Err(gone());
        }
        if let Ok(mut passwords) = self.passwords.lock() {
            passwords.push((id.to_owned(), password.to_owned()));
        }
        Ok(())
    }

    async fn taken_away(&self, id: &str) -> Result<(), Failure> {
        self.answering()?;
        if let Ok(mut held) = self.accounts.lock() {
            held.retain(|one| one.id != id);
        }
        Ok(())
    }

    async fn switched_off(&self, id: &str) -> Result<(), Failure> {
        self.answering()?;
        self.changed(id, |one| one.access.disabled = true);
        Ok(())
    }
}

fn inviting(name: &str) -> (Scratch, Inviting) {
    let dir = Scratch::new(name);
    let inviting = Inviting::in_directory(dir.path());
    (dir, inviting)
}

fn detail(outcome: Result<Member, Failure>) -> String {
    match outcome {
        Err(Failure::Refused { detail, .. }) => detail,
        other => format!("not refused: {other:?}"),
    }
}

/// Let what puts a cut-off making right run for a minute.
async fn put_right(inviting: &Inviting, server: &Kept, said: &Heard) {
    let _ = tokio::time::timeout(
        std::time::Duration::from_secs(60),
        inviting.put_right(server, said),
    )
    .await;
}

#[tokio::test]
async fn an_account_made_holds_its_password_and_leaves_no_note() {
    let (dir, inviting) = inviting("inviting-made");
    let server = Kept::cut(Cut::Nowhere);

    let made = inviting.invited(&server, "Ana", PASSWORD).await.ok();

    assert_eq!(made.as_ref().map(|one| one.id.as_str()), Some("Ana-id"));
    assert!(made.is_some_and(|one| one.claimed));
    assert_eq!(
        server.passwords.lock().map(|held| held.clone()).ok(),
        Some(vec![("Ana-id".to_owned(), PASSWORD.to_owned())])
    );
    assert!(!dir.path().join(NOTE_FILE).exists());
}

#[tokio::test]
async fn an_account_whose_password_is_refused_is_taken_away_at_once() {
    let (dir, inviting) = inviting("inviting-finishing");
    let server = Kept::cut(Cut::Finishing);

    assert!(inviting.invited(&server, "Ana", PASSWORD).await.is_err());

    assert_eq!(server.named("Ana"), None);
    assert!(server.named("Owner").is_some());
    assert!(!dir.path().join(NOTE_FILE).exists());
}

#[tokio::test(start_paused = true)]
async fn an_account_left_without_its_password_is_taken_away_once_the_server_answers_again() {
    let (dir, cut) = inviting("inviting-dark");
    let server = Kept::cut(Cut::FinishingForGood);
    let told = detail(cut.invited(&server, "Ana", PASSWORD).await);
    assert!(told.contains("may be there without its password"), "{told}");
    assert!(server.named("Ana").is_some());
    let note = std::fs::read_to_string(dir.path().join(NOTE_FILE)).unwrap_or_default();
    assert!(
        note.contains("Ana-id") && !note.contains(PASSWORD),
        "{note}"
    );

    let again = Inviting::in_directory(dir.path());
    let said = Heard::default();
    put_right(&again, &server, &said).await;
    assert_eq!(said.said().len(), 1, "{:?}", said.said());
    assert!(server.named("Ana").is_some());

    server.set(Cut::Nowhere, false);
    put_right(&again, &server, &said).await;
    assert_eq!(server.named("Ana"), None);
    assert!(!dir.path().join(NOTE_FILE).exists());
    assert!(again.invited(&server, "Ana", PASSWORD).await.is_ok());
}

#[tokio::test(start_paused = true)]
async fn an_account_somebody_signed_in_to_meanwhile_is_switched_off_and_named_once() {
    let (dir, inviting) = inviting("inviting-used");
    let server = Kept::cut(Cut::FinishingForGood);
    assert!(inviting.invited(&server, "Ana", PASSWORD).await.is_err());
    server.set(Cut::Nowhere, false);
    server.changed("Ana-id", |one| {
        one.last_seen = Some(Instant::from_seconds(1_800_000_000));
    });

    let said = Heard::default();
    put_right(&inviting, &server, &said).await;

    assert!(server.named("Ana").is_some_and(|one| one.access.disabled));
    let lines = said.said();
    assert!(
        matches!(lines.as_slice(), [one] if one.contains("Ana") && one.contains("switched off")),
        "{lines:?}"
    );

    let told = detail(inviting.invited(&server, "Bea", PASSWORD).await);
    assert!(told.contains("Ana") && told.contains("ask again"), "{told}");
    assert_eq!(server.named("Bea"), None);
    assert!(!dir.path().join(NOTE_FILE).exists());
    assert!(inviting.invited(&server, "Bea", PASSWORD).await.is_ok());
}

#[tokio::test]
async fn an_account_whose_id_was_never_answered_is_switched_off_and_never_taken_away() {
    let (dir, inviting) = inviting("inviting-unanswered");
    let server = Kept::cut(Cut::Making);
    let told = detail(inviting.invited(&server, "Ana", PASSWORD).await);
    assert!(told.contains("switched off and kept"), "{told}");
    assert!(!dir.path().join(NOTE_FILE).exists());
    assert!(server.named("Ana").is_some_and(|one| one.access.disabled));
    assert!(server
        .named("Owner")
        .is_some_and(|one| !one.access.disabled));
}

#[tokio::test]
async fn an_account_that_administers_the_server_by_then_is_named_and_not_touched() {
    let (_dir, inviting) = inviting("inviting-administrator");
    let server = Kept::cut(Cut::FinishingForGood);
    assert!(inviting.invited(&server, "Ana", PASSWORD).await.is_err());
    server.set(Cut::Nowhere, false);
    server.changed("Ana-id", |one| {
        one.access = Access {
            administrator: true,
            ..Access::default()
        };
    });

    let told = detail(inviting.invited(&server, "Bea", PASSWORD).await);

    assert!(told.contains("administers"), "{told}");
    assert!(server
        .named("Ana")
        .is_some_and(|one| one.access.administrator && !one.access.disabled));
}

#[tokio::test]
async fn a_name_that_is_taken_is_refused_and_its_account_left_alone() {
    let (dir, inviting) = inviting("inviting-taken");
    let server = Kept::cut(Cut::Nowhere);

    let told = detail(inviting.invited(&server, "OWNER", PASSWORD).await);

    assert!(told.contains("already"), "{told}");
    assert_eq!(server.held(), [member("owner-id", "Owner")]);
    assert!(!dir.path().join(NOTE_FILE).exists());
}

#[tokio::test]
async fn nobody_is_invited_where_the_making_cannot_be_noted_or_a_note_cannot_be_read() {
    let server = Kept::cut(Cut::Nowhere);
    let nowhere = Inviting::in_directory(std::path::Path::new("/lemonfiber-not-a-directory"));
    let told = detail(nowhere.invited(&server, "Ana", PASSWORD).await);
    assert!(told.contains(NOTE_FILE), "{told}");

    let (dir, inviting) = inviting("inviting-unreadable");
    let _ = std::fs::write(dir.path().join(NOTE_FILE), "not a note");
    assert!(detail(inviting.invited(&server, "Ana", PASSWORD).await).contains(NOTE_FILE));
    let _ = std::fs::remove_file(dir.path().join(NOTE_FILE));
    let _ = std::fs::create_dir(dir.path().join(NOTE_FILE));
    assert!(detail(inviting.invited(&server, "Ana", PASSWORD).await).contains(NOTE_FILE));

    assert_eq!(server.held(), [member("owner-id", "Owner")]);
}

#[tokio::test]
async fn a_note_of_an_account_the_server_does_not_hold_is_let_go() {
    let (dir, inviting) = inviting("inviting-gone");
    let server = Kept::cut(Cut::FinishingForGood);
    assert!(inviting.invited(&server, "Ana", PASSWORD).await.is_err());
    server.set(Cut::Nowhere, false);
    assert!(server.taken_away("Ana-id").await.is_ok());
    assert!(inviting.invited(&server, "Bea", PASSWORD).await.is_ok());
    assert!(!dir.path().join(NOTE_FILE).exists());
}

#[cfg(unix)]
#[tokio::test]
async fn the_note_is_its_owners_alone() {
    use std::os::unix::fs::PermissionsExt as _;

    let (dir, inviting) = inviting("inviting-mode");
    let server = Kept::cut(Cut::FinishingForGood);
    assert!(inviting.invited(&server, "Ana", PASSWORD).await.is_err());
    let mode = std::fs::metadata(dir.path().join(NOTE_FILE))
        .map(|held| held.permissions().mode() & 0o777)
        .ok();
    assert_eq!(mode, Some(0o600));
}
