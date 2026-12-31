//! The upstream as a decline service.

use async_trait::async_trait;
use lemonfiber_ports::service::{
    ActedOn, ClaimMade, ClaimedAt, Claiming, Claims, CodeUsed, Declined, Declining, Failure,
    HoldAside, Invitations, KeyHeld, Lapsed, LeftBecause, LockStanding, LockUntold, LockedOut,
    LockedOuts, LocksOf, Reaching, TakenBack, UnreadLock,
};

use super::Upstream;

/// What a claim comes to, by the secret it is made with and how long the password is.
fn claimed(secret: &str, password: &str) -> Claiming {
    match (secret, password.len()) {
        ("used", _) => Claiming::Used,
        ("closed", _) => Claiming::NotOpen,
        ("beside", _) => Claiming::ClaimedNotAlone,
        ("doubted", _) => Claiming::NotCertain,
        ("before", _) => Claiming::Earlier,
        ("unanswered", _) => Claiming::Unchanged,
        (_, 0..8) => Claiming::TooShort { least: 8 },
        _ => Claiming::Claimed,
    }
}

#[async_trait]
impl Declining for Upstream {
    async fn hold(
        &self,
        key: &str,
        pins: &[String],
        server: Option<ActedOn>,
    ) -> Result<(), Failure> {
        self.tell(format!("hold {key} {pins:?} {server:?}"));
        Ok(())
    }
    async fn held(&self) -> Result<Option<KeyHeld>, Failure> {
        self.tell("held".to_owned());
        Ok(Some(KeyHeld {
            key: lemonfiber_ports::fingerprint("decline-key"),
            pins: vec!["ab".repeat(32), "cd".repeat(32)],
            server: Some(ActedOn {
                native: "jellyfin".to_owned(),
                address: "https://media:8920".to_owned(),
                locks: Some(LocksOf::Everybody),
            }),
        }))
    }
    async fn apply_invitations(&self, invitations: &Invitations) -> Result<(), Failure> {
        self.tell(format!("apply_invitations {invitations:?}"));
        Ok(())
    }
    async fn refusals(&self) -> Result<Vec<Declined>, Failure> {
        self.tell("refusals".to_owned());
        Ok(vec![Declined {
            token: "ab".repeat(32),
            account: "a7f3".to_owned(),
            at: 1_799_500_000,
        }])
    }
    async fn lapses(&self) -> Result<Vec<Lapsed>, Failure> {
        self.tell("lapses".to_owned());
        Ok([
            TakenBack::Removed,
            TakenBack::SwitchedOff,
            TakenBack::Left {
                why: LeftBecause::Claimed,
            },
        ]
        .into_iter()
        .map(|outcome| Lapsed {
            token: "cd".repeat(32),
            account: "b8e4".to_owned(),
            name: "Bo".to_owned(),
            issued: 1_799_086_400,
            at: 1_800_086_400,
            outcome,
        })
        .collect())
    }
    async fn claim(&self, secret: &str, password: &str) -> Result<Claiming, Failure> {
        self.tell(format!("claim {secret} {}", password.len()));
        Ok(claimed(secret, password))
    }
    async fn claims(&self) -> Result<Claims, Failure> {
        self.tell("claims".to_owned());
        Ok(Claims {
            claims: [ClaimedAt::Page, ClaimedAt::Contract]
                .into_iter()
                .map(|by| ClaimMade {
                    token: "ab".repeat(32),
                    account: "a7f3".to_owned(),
                    name: "Ana".to_owned(),
                    at: 1_799_500_000,
                    by,
                    finished: by == ClaimedAt::Page,
                    not_alone: by == ClaimedAt::Page,
                })
                .collect(),
            codes: vec![CodeUsed {
                account: "b8e4".to_owned(),
                at: 1_799_400_000,
            }],
        })
    }
    async fn locks(&self) -> Result<LockedOuts, Failure> {
        self.tell("locks".to_owned());
        Ok(LockedOuts {
            locks: [
                LockStanding::Held,
                LockStanding::Lifted,
                LockStanding::LeftOff,
                LockStanding::NotTold {
                    why: LockUntold::Late,
                },
            ]
            .into_iter()
            .map(|standing| LockedOut {
                account: "a7f3".to_owned(),
                name: Some("Ana".to_owned()),
                administrator: false,
                at: 1_799_600_000,
                until: 1_799_600_900,
                standing,
                aside: (standing == LockStanding::Held).then(|| HoldAside {
                    provider: "own".to_owned(),
                    allowed: 5,
                }),
                refused_since: (standing == LockStanding::Held).then_some(1_799_600_950),
            })
            .collect(),
            unlooked_since: Some(1_799_700_000),
            unread: vec![UnreadLock {
                number: Some(9),
                met: 1_799_650_000,
            }],
        })
    }
    async fn page(&self) -> Result<String, Failure> {
        self.tell("page".to_owned());
        Ok("/decline/{token}".to_owned())
    }
    async fn reaches(&self) -> Result<Reaching, Failure> {
        self.tell("reaches".to_owned());
        Ok(Reaching::Silent)
    }
}
