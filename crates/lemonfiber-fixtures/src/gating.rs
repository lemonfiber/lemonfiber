//! lemonfiber's own guards, held in memory as their plugins hold them.
//!
//! The request gate admits what it was last told to and answers each credential by its
//! SHA-256, and the decline service holds the key and the invitations it was last handed
//! and answers the refusals and lapses a test gives it.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use async_trait::async_trait;
use lemonfiber_ports::digest::sha256;
use lemonfiber_ports::service::{
    ActedOn, Admitted, Claiming, Claims, Declined, Declining, Failure, GateEntry, GateRecord,
    Gated, Gating, HeldBack, Invitations, KeyHeld, Lapsed, LockedOuts, Reaching,
};

/// What the request gate's refusals name it as.
const GATE: &str = "the request gate";

/// What the decline service's refusals name it as.
const DECLINE: &str = "the decline service";

/// The value behind `held`, or what it held when a test thread panicked holding it.
fn read<T: Clone>(held: &Mutex<T>) -> T {
    held.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// `held` set to `value`.
fn write<T>(held: &Mutex<T>, value: T) {
    *held.lock().unwrap_or_else(PoisonError::into_inner) = value;
}

/// The refusal `service` answers `operation` with, where it is one of `refused`.
fn refusal(
    service: &str,
    refused: &BTreeSet<&'static str>,
    operation: &str,
) -> Result<(), Failure> {
    if refused.contains(operation) {
        return Err(Failure::Refused {
            service: service.to_owned(),
            detail: format!("it refused {operation}"),
        });
    }
    Ok(())
}

/// What `service` answers once it took what it was handed: nothing, the once it is cut off.
fn answered(service: &str, cut_off: &AtomicBool) -> Result<(), Failure> {
    if cut_off.swap(false, Ordering::Relaxed) {
        return Err(Failure::Refused {
            service: service.to_owned(),
            detail: "it took the call and gave no whole answer".to_owned(),
        });
    }
    Ok(())
}

/// What `service` answers once it was cut off for good, where it was: nothing.
fn vanished(service: &str, gone: &AtomicBool, cut_off: &AtomicBool) -> Result<(), Failure> {
    if gone.load(Ordering::Relaxed) && !cut_off.load(Ordering::Relaxed) {
        return Err(Failure::Refused {
            service: service.to_owned(),
            detail: "it is gone".to_owned(),
        });
    }
    Ok(())
}

/// The request gate, as its plugin answers `request.gate`.
#[derive(Default)]
pub struct Gate {
    /// The routes it admits, as it was last told them.
    routes: Mutex<Vec<Gated>>,
    /// What it answers it admits whatever it is told, where a test fixes that.
    fixed: Option<Vec<Admitted>>,
    /// Its record of refusals and forwarded removals, the oldest it still keeps first.
    record: Vec<GateEntry>,
    /// The routes it holds back.
    held_back: Vec<HeldBack>,
    /// The operations it refuses.
    refused: BTreeSet<&'static str>,
    /// Whether the next key it takes is taken and never answered.
    cut_off: AtomicBool,
    /// Whether it answers nothing once it was cut off.
    gone: AtomicBool,
}

impl Gate {
    /// A gate admitting `routes`.
    #[must_use]
    pub fn admitting(routes: Vec<Gated>) -> Self {
        Self {
            routes: Mutex::new(routes),
            ..Self::default()
        }
    }

    /// The same gate, answering it admits `admitted` whatever it is told.
    #[must_use]
    pub fn answering(mut self, admitted: Vec<Admitted>) -> Self {
        self.fixed = Some(admitted);
        self
    }

    /// The same gate, keeping `record`, the oldest entry first.
    #[must_use]
    pub fn recording(mut self, record: Vec<GateEntry>) -> Self {
        self.record = record;
        self
    }

    /// The same gate, holding back `held`.
    #[must_use]
    pub fn holding_back(mut self, held: Vec<HeldBack>) -> Self {
        self.held_back = held;
        self
    }

    /// The same gate, refusing each of `operations`.
    #[must_use]
    pub fn refusing(mut self, operations: &[&'static str]) -> Self {
        self.refused.extend(operations);
        self
    }

    /// The same gate, gone for good as it takes the next routes: it never says so, and
    /// answers nothing after it.
    #[must_use]
    pub fn gone(self) -> Self {
        self.gone.store(true, Ordering::Relaxed);
        self.cut_off()
    }

    /// The same gate, cut off once: it takes the next routes and never says so.
    #[must_use]
    pub fn cut_off(self) -> Self {
        self.cut_off.store(true, Ordering::Relaxed);
        self
    }

    /// Every route it admits now, as it was last told them.
    #[must_use]
    pub fn routes(&self) -> Vec<Gated> {
        read(&self.routes)
    }

    /// The token hashes it admits on the route under `path`, where it has one.
    #[must_use]
    pub fn tokens(&self, path: &str) -> Option<Vec<String>> {
        self.routes()
            .into_iter()
            .find(|route| route.path == path)
            .map(|route| route.tokens)
    }

    /// Admit `tokens` under `route`, refused where it admits no such route.
    fn tokens_admitted(&self, route: &str, tokens: &[String]) -> Result<(), Failure> {
        refusal(GATE, &self.refused, "admit_tokens")?;
        let mut routes = self.routes();
        let Some(admitting) = routes.iter_mut().find(|one| one.path == route) else {
            return Err(Failure::Refused {
                service: GATE.to_owned(),
                detail: format!("it admits no route under {route}"),
            });
        };
        admitting.tokens = tokens.to_vec();
        write(&self.routes, routes);
        Ok(())
    }
}

#[async_trait]
impl Gating for Gate {
    async fn admit(&self, routes: &[Gated]) -> Result<(), Failure> {
        refusal(GATE, &self.refused, "admit")?;
        vanished(GATE, &self.gone, &self.cut_off)?;
        write(&self.routes, routes.to_vec());
        answered(GATE, &self.cut_off)
    }

    async fn admitted(&self) -> Result<Vec<Admitted>, Failure> {
        refusal(GATE, &self.refused, "admitted")?;
        vanished(GATE, &self.gone, &self.cut_off)?;
        Ok(self
            .fixed
            .clone()
            .unwrap_or_else(|| self.routes().iter().map(Admitted::of).collect()))
    }

    async fn admit_tokens(&self, route: &str, tokens: &[String]) -> Result<(), Failure> {
        self.tokens_admitted(route, tokens)
    }

    async fn record(&self, after: u64) -> Result<GateRecord, Failure> {
        refusal(GATE, &self.refused, "record")?;
        let entries: Vec<GateEntry> = self
            .record
            .iter()
            .filter(|entry| entry.seq > after)
            .cloned()
            .collect();
        let lost = entries
            .first()
            .map_or(0, |first| first.seq.saturating_sub(after + 1));
        Ok(GateRecord { entries, lost })
    }

    async fn held_back(&self) -> Result<Vec<HeldBack>, Failure> {
        refusal(GATE, &self.refused, "held_back")?;
        Ok(self.held_back.clone())
    }
}

/// The decline service, as its plugin answers `invite.decline`.
#[derive(Default)]
pub struct Decline {
    /// The key it was handed and the certificates it accepts, the key itself.
    key: Mutex<Option<(String, Vec<String>)>>,
    /// The media server it was last told it acts on.
    server: Mutex<Option<ActedOn>>,
    /// The key it answers it holds whatever it is handed, where a test fixes that.
    fixed: Option<String>,
    /// The invitations it was last handed.
    invitations: Mutex<Option<Invitations>>,
    /// What another act does each time it is handed invitations.
    meanwhile: Option<Box<dyn Fn() + Send + Sync>>,
    /// The invitations it declined.
    refusals: Vec<Declined>,
    /// The invitations it took back, or looked at and left, as their windows closed.
    lapses: Vec<Lapsed>,
    /// What it answers a claim with.
    claiming: Option<Claiming>,
    /// The claims it recorded.
    claims: Claims,
    /// The secret of each claim it was asked to make, in order.
    presented: Mutex<Vec<String>>,
    /// The accounts the media server locked, nothing where it lifts its own locks.
    locks: Mutex<Option<LockedOuts>>,
    /// Where it serves the page an invitation is answered on.
    page: String,
    /// The operations it refuses.
    refused: BTreeSet<&'static str>,
    /// Whether the next key it takes is taken and never answered.
    cut_off: AtomicBool,
    /// Whether it answers nothing once it was cut off.
    gone: AtomicBool,
}

impl Decline {
    /// A decline service holding `key`, accepting `pins`.
    #[must_use]
    pub fn holding(key: &str, pins: &[&str]) -> Self {
        Self {
            key: Mutex::new(Some((
                key.to_owned(),
                pins.iter().map(|pin| (*pin).to_owned()).collect(),
            ))),
            ..Self::default()
        }
    }

    /// The same service, answering it holds `key` whatever it is handed.
    #[must_use]
    pub fn answering(mut self, key: &str) -> Self {
        self.fixed = Some(key.to_owned());
        self
    }

    /// The same service, handed `invitations` already.
    #[must_use]
    pub fn handed(self, invitations: Invitations) -> Self {
        write(&self.invitations, Some(invitations));
        self
    }

    /// The same service, with `another` acting each time it is handed invitations.
    #[must_use]
    pub fn meanwhile(mut self, another: impl Fn() + Send + Sync + 'static) -> Self {
        self.meanwhile = Some(Box::new(another));
        self
    }

    /// The same service, answering it declined `refusals`.
    #[must_use]
    pub fn declining(mut self, refusals: Vec<Declined>) -> Self {
        self.refusals = refusals;
        self
    }

    /// The same service, answering it took back or left `lapses`.
    #[must_use]
    pub fn lapsing(mut self, lapses: Vec<Lapsed>) -> Self {
        self.lapses = lapses;
        self
    }

    /// The same service, answering every claim with `claiming` and `claims` as those made.
    #[must_use]
    pub fn claiming(mut self, claiming: Claiming, claims: Claims) -> Self {
        self.claiming = Some(claiming);
        self.claims = claims;
        self
    }

    /// The same service, answering that the media server locked `locks`.
    #[must_use]
    pub fn locking(self, locks: LockedOuts) -> Self {
        self.now_locking(locks);
        self
    }

    /// Answer from now on that the media server locked `locks`.
    pub fn now_locking(&self, locks: LockedOuts) {
        write(&self.locks, Some(locks));
    }

    /// Answer from now on that the media server lifts its own locks.
    pub fn now_lifting_its_own(&self) {
        write(&self.locks, None);
    }

    /// The secret of each claim it was asked to make, in order.
    #[must_use]
    pub fn presented(&self) -> Vec<String> {
        read(&self.presented)
    }

    /// The same service, serving its page at `page`.
    #[must_use]
    pub fn paging(mut self, page: &str) -> Self {
        page.clone_into(&mut self.page);
        self
    }

    /// The same service, refusing each of `operations`.
    #[must_use]
    pub fn refusing(mut self, operations: &[&'static str]) -> Self {
        self.refused.extend(operations);
        self
    }

    /// The same service, gone for good as it takes the next key: it never says so, and
    /// answers nothing after it.
    #[must_use]
    pub fn gone(self) -> Self {
        self.gone.store(true, Ordering::Relaxed);
        self.cut_off()
    }

    /// The same service, cut off once: it takes the next key and never says so.
    #[must_use]
    pub fn cut_off(self) -> Self {
        self.cut_off.store(true, Ordering::Relaxed);
        self
    }

    /// The key it holds, the key itself, where it holds one.
    #[must_use]
    pub fn key(&self) -> Option<String> {
        read(&self.key).map(|(key, _)| key)
    }

    /// The certificates it accepts, each by its SHA-256.
    #[must_use]
    pub fn pins(&self) -> Vec<String> {
        read(&self.key).map(|(_, pins)| pins).unwrap_or_default()
    }

    /// The invitations it was last handed, where it was handed any.
    #[must_use]
    pub fn invitations(&self) -> Option<Invitations> {
        read(&self.invitations)
    }
}

/// `service` handed `invitations`, with what another act does meanwhile.
fn handed(service: &Decline, invitations: &Invitations) -> Result<(), Failure> {
    refusal(DECLINE, &service.refused, "apply_invitations")?;
    write(&service.invitations, Some(invitations.clone()));
    if let Some(another) = &service.meanwhile {
        another();
    }
    Ok(())
}

#[async_trait]
impl Declining for Decline {
    async fn hold(
        &self,
        key: &str,
        pins: &[String],
        server: Option<ActedOn>,
    ) -> Result<(), Failure> {
        refusal(DECLINE, &self.refused, "hold")?;
        vanished(DECLINE, &self.gone, &self.cut_off)?;
        write(&self.key, Some((key.to_owned(), pins.to_vec())));
        write(&self.server, server.or_else(|| read(&self.server)));
        answered(DECLINE, &self.cut_off)
    }

    async fn held(&self) -> Result<Option<KeyHeld>, Failure> {
        refusal(DECLINE, &self.refused, "held")?;
        vanished(DECLINE, &self.gone, &self.cut_off)?;
        Ok(read(&self.key).map(|(key, pins)| KeyHeld {
            key: sha256(self.fixed.as_deref().unwrap_or(&key)),
            pins,
            server: read(&self.server),
        }))
    }

    async fn apply_invitations(&self, invitations: &Invitations) -> Result<(), Failure> {
        handed(self, invitations)
    }

    async fn refusals(&self) -> Result<Vec<Declined>, Failure> {
        refusal(DECLINE, &self.refused, "refusals")?;
        Ok(self.refusals.clone())
    }

    async fn lapses(&self) -> Result<Vec<Lapsed>, Failure> {
        refusal(DECLINE, &self.refused, "lapses")?;
        Ok(self.lapses.clone())
    }

    async fn claim(&self, secret: &str, _: &str) -> Result<Claiming, Failure> {
        crate::noted(&self.presented, secret.to_owned());
        refusal(DECLINE, &self.refused, "claim")?;
        Ok(self.claiming.unwrap_or(Claiming::NotOpen))
    }

    async fn claims(&self) -> Result<Claims, Failure> {
        refusal(DECLINE, &self.refused, "claims")?;
        Ok(self.claims.clone())
    }

    async fn locks(&self) -> Result<LockedOuts, Failure> {
        refusal(DECLINE, &self.refused, "locks")?;
        read(&self.locks).ok_or_else(|| Failure::Unsupported {
            service: DECLINE.to_owned(),
            detail: "the media server lifts its own locks".to_owned(),
            behind: None,
        })
    }

    async fn page(&self) -> Result<String, Failure> {
        refusal(DECLINE, &self.refused, "page")?;
        Ok(self.page.clone())
    }

    async fn reaches(&self) -> Result<Reaching, Failure> {
        refusal(DECLINE, &self.refused, "reaches")?;
        Ok(Reaching::Answered)
    }
}

#[cfg(test)]
mod tests;
