//! The proofs an installed plugin still owes, and the services they are asked of.

use super::super::Proving;
use super::Installed;

impl Installed {
    /// Each proof it still owes, not yet asked: each of [`Self::owed`] among the proofs it
    /// keeps.
    #[must_use]
    pub fn owed_proofs(&self) -> Vec<Proving> {
        let speaking = self
            .services
            .iter()
            .filter(|placed| !placed.speaks.is_empty())
            .map(|placed| super::super::speaking(&placed.service));
        let running = self.run_proofs.iter().map(super::super::run_proof);
        let requesting = self.request_proofs.iter().map(super::super::request_proof);
        speaking
            .chain(running)
            .chain(requesting)
            .filter(|proof| self.owed.contains(&proof.proof))
            .collect()
    }

    /// Each of its services a proof it still owes is asked of, whether or not it was asked yet.
    #[must_use]
    pub fn owing(&self) -> Vec<String> {
        let mut owing: Vec<String> = self
            .owed_proofs()
            .into_iter()
            .filter_map(|proof| proof.of)
            .collect();
        owing.sort();
        owing.dedup();
        owing
    }

    /// Each of [`Self::owing`] a proof was asked of and did not hold, which its mark says: held
    /// back from every start but the act that asks that proof again. One not asked yet is
    /// started by the next start, which asks it.
    #[must_use]
    pub fn failing(&self) -> Vec<String> {
        let mut failing = self.owing();
        failing.retain(|service| self.marked.iter().any(|mark| mark.service == *service));
        failing
    }
}
