use std::sync::Mutex;

use async_trait::async_trait;

use super::{told, unrefused};
use crate::ports::digest::sha256;
use crate::ports::service::{Failure, Guarded, Guarding, Presented, Tried};

/// A guard enforcing one envelope, or none, taking another where `taking`.
struct Enforcing {
    held: Mutex<Option<Guarded>>,
    taking: bool,
}

impl Enforcing {
    fn new(held: Option<Guarded>, taking: bool) -> Self {
        Self {
            held: Mutex::new(held),
            taking,
        }
    }

    fn held(&self) -> Option<Guarded> {
        self.held.lock().ok().and_then(|held| held.clone())
    }
}

#[async_trait]
impl Guarding for Enforcing {
    async fn guard(&self, guarded: &Guarded) -> Result<(), Failure> {
        if !self.taking {
            return Err(Failure::Refused {
                service: "guard".to_owned(),
                detail: "no".to_owned(),
            });
        }
        if let Ok(mut held) = self.held.lock() {
            *held = Some(guarded.clone());
        }
        Ok(())
    }

    async fn guarding(&self) -> Result<Option<Guarded>, Failure> {
        Ok(self.held())
    }

    async fn certificate(&self) -> Result<Presented, Failure> {
        Ok(Presented {
            fingerprint: String::new(),
        })
    }

    async fn tried(&self) -> Result<Vec<Tried>, Failure> {
        Ok(Vec::new())
    }
}

fn keeping(keys: &[&str]) -> Guarded {
    let mut keys: Vec<String> = keys.iter().map(|key| sha256(key)).collect();
    keys.sort_unstable();
    Guarded {
        kept_out: keys,
        ..lemonfiber_fixtures::upstream::stream::guarded()
    }
}

#[tokio::test]
async fn a_new_key_is_named_beside_the_old_ones_and_nothing_else_changes() {
    let guard = Enforcing::new(Some(keeping(&["old"])), true);
    assert_eq!(told(&guard, sha256("new")).await, Ok(()));
    assert_eq!(guard.held(), Some(keeping(&["old", "new"])));
}

#[tokio::test]
async fn a_guard_refusing_the_key_already_or_letting_nobody_in_is_handed_nothing() {
    for held in [Some(keeping(&["new"])), None] {
        let guard = Enforcing::new(held.clone(), false);
        assert_eq!(told(&guard, sha256("new")).await, Ok(()));
        assert_eq!(guard.held(), held);
    }
}

#[tokio::test]
async fn a_guard_not_taking_the_key_says_why_without_naming_it() {
    let guard = Enforcing::new(Some(keeping(&["old"])), false);
    let why = told(&guard, sha256("new")).await.err().unwrap_or_default();
    assert!(why.contains("could not be told"), "{why}");
    assert!(!why.contains(&sha256("new")), "{why}");
    assert_eq!(guard.held(), Some(keeping(&["old"])));
}

#[test]
fn keys_a_guard_leaves_out_are_counted() {
    let wanted = keeping(&["one", "two"]);
    assert_eq!(unrefused(&wanted, Some(&wanted)), None);
    for held in [Some(keeping(&["one"])), None] {
        let missing = if held.is_some() {
            "refuse 1 of"
        } else {
            "refuse 2 of"
        };
        assert!(
            unrefused(&wanted, held.as_ref()).is_some_and(|said| said.contains(missing)),
            "{held:?}"
        );
    }
}
