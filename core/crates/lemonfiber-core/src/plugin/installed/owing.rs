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

    /// Each of its services a proof it still owes is asked of, held back until that proof
    /// holds.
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
}
