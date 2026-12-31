//! The upstream as an identity source.

use async_trait::async_trait;
use lemonfiber_ports::service::{
    Access, Allowed, Certificate, Closed, ClosedBy, Failure, HoldAside, Household, Invited, Locks,
    MediaServer, Member, NamedLibrary, Opening, PasswordChanged, PasswordsChanged, Session,
    SignInCode, Signed, Unrated, Untried,
};

use super::{Upstream, SERVICE};

#[async_trait]
impl MediaServer for Upstream {
    async fn startup_completed(&self) -> Result<bool, Failure> {
        Ok(false)
    }
    async fn create_admin(&self, name: &str, password: &str) -> Result<(), Failure> {
        self.tell(format!("admin {name} {}", password.len()));
        Ok(())
    }
    async fn replace_admin_password(&self, replacement: &str) -> Result<(), Failure> {
        self.tell(format!("rotated {}", replacement.len()));
        Ok(())
    }
}

#[async_trait]
impl Household for Upstream {
    async fn household(&self) -> Result<Vec<Member>, Failure> {
        Ok(vec![Member {
            id: "a7f3".to_owned(),
            name: "Ana".to_owned(),
            claimed: true,
            tells_password: true,
            last_signed_in: None,
            locks: Some(Locks::After { wrong: 5 }),
            taken_out: lemonfiber_ports::service::TakenOut::Kept,
            access: Access {
                every_library: false,
                libraries: vec!["films".to_owned()],
                age_limit: Some(12),
                unrated: Unrated::LetThrough,
                administrator: false,
                disabled: false,
            },
            last_seen: Some(lemonfiber_ports::Instant::from_seconds(1_791_532_800)),
        }])
    }
    async fn whoever(
        &self,
        name: &str,
        password: &str,
        device: &str,
    ) -> Result<Option<Signed>, Failure> {
        Ok(
            (password == crate::passwords::a_password()).then(|| Signed {
                id: name.to_owned(),
                token: format!("token-for-{device}"),
            }),
        )
    }
    async fn standing(&self, signed: &Signed) -> Result<bool, Failure> {
        Ok(signed.id == "ana" && signed.token == "token")
    }
    async fn reset(&self, id: &str, password: &str, owed: bool) -> Result<(), Failure> {
        self.tell(format!("reset {id} {} {owed}", password.len()));
        Ok(())
    }
    async fn unhold(&self, id: &str, aside: &HoldAside) -> Result<(), Failure> {
        self.tell(format!("unhold {id} {} {}", aside.provider, aside.allowed));
        Ok(())
    }
    async fn invite(&self, name: &str, password: Option<&str>) -> Result<Member, Failure> {
        self.tell(format!("invite {name} {:?}", password.map(str::len)));
        Ok(Member {
            name: name.to_owned(),
            ..Member::default()
        })
    }
    async fn withdraw(&self, id: &str) -> Result<(), Failure> {
        self.tell(format!("withdraw {id}"));
        Ok(())
    }
    async fn when_invited(
        &self,
        since: lemonfiber_ports::Instant,
    ) -> Result<Vec<Invited>, Failure> {
        Ok(vec![Invited {
            member: "a7f3".to_owned(),
            at: Some(since),
        }])
    }
    async fn passwords_changed(
        &self,
        since: lemonfiber_ports::Instant,
    ) -> Result<PasswordsChanged, Failure> {
        Ok(PasswordsChanged {
            reaches_back: true,
            changed: vec![PasswordChanged {
                member: "a7f3".to_owned(),
                at: Some(since),
            }],
        })
    }
    async fn libraries(&self) -> Result<Vec<NamedLibrary>, Failure> {
        Ok(vec![NamedLibrary {
            id: "films".to_owned(),
            name: "Films".to_owned(),
        }])
    }
    async fn ratings(&self) -> Result<Vec<Certificate>, Failure> {
        Ok(vec![Certificate {
            name: "12A".to_owned(),
            age: 12,
        }])
    }
    async fn country(&self) -> Result<Option<String>, Failure> {
        Ok(Some("GB".to_owned()))
    }
    async fn allow(&self, id: &str, allowed: &Allowed) -> Result<(), Failure> {
        self.tell(format!("allow {id} {allowed:?}"));
        Ok(())
    }
    async fn claimable(&self, id: &str, allowed: &Allowed) -> Result<(), Failure> {
        self.tell(format!("claimable {id} {allowed:?}"));
        Ok(())
    }
    async fn suspend(&self, id: &str) -> Result<(), Failure> {
        self.tell(format!("suspend {id}"));
        Err(Failure::Refused {
            service: SERVICE.to_owned(),
            detail: "the administrator cannot be switched off".to_owned(),
        })
    }
    async fn sessions(&self, member: &str) -> Result<Vec<Session>, Failure> {
        Ok(vec![Session {
            device_id: format!("{member}-phone"),
            device: "Phone".to_owned(),
            client: "Player".to_owned(),
            last_seen: None,
        }])
    }
    async fn signs_devices_in(&self) -> Result<bool, Failure> {
        Ok(true)
    }
    async fn sign_in_by_code(&self, device: &str) -> Result<SignInCode, Failure> {
        Ok(SignInCode {
            id: format!("code-for-{device}"),
            code: "4XQZ".to_owned(),
            approve_at: "https://accounts.example/link".to_owned(),
            lapses_at: lemonfiber_ports::Instant::from_seconds(1_791_533_700),
        })
    }
    async fn lock_after(&self, id: &str, wrong: u32) -> Result<(), Failure> {
        self.tell(format!("lock {id} {wrong}"));
        Ok(())
    }
    async fn never_lock(&self, id: &str) -> Result<(), Failure> {
        self.tell(format!("never lock {id}"));
        Err(Failure::Closed {
            service: SERVICE.to_owned(),
            closed: Closed {
                by: ClosedBy::NotTold,
                until: Some(lemonfiber_ports::Instant::from_seconds(1_800_000_000)),
                opens: "Switch the account on under Users".to_owned(),
            },
        })
    }
    async fn opens_without_password(&self, id: &str) -> Result<Opening, Failure> {
        Ok(opening(id))
    }
    async fn signed_by_code(&self, id: &str) -> Result<Option<Signed>, Failure> {
        Ok((id == "code-for-phone").then(|| Signed {
            id: "a7f3".to_owned(),
            token: "token".to_owned(),
        }))
    }
}

/// What trying account `id` without a password came to.
fn opening(id: &str) -> Opening {
    match id {
        "a7f3" => Opening::Asks,
        "b8e4" => Opening::Opens,
        "off" => Opening::Untried {
            because: Untried::Off,
        },
        by => Opening::Untried {
            because: Untried::Outside { by: by.to_owned() },
        },
    }
}
