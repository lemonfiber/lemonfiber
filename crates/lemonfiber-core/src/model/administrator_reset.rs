//! What resetting another administrator of the media server came to.

use serde::Serialize;

use super::ResetSignedOut;

/// A password shown once: to the operator, in the answer to the command that set it.
///
/// It has no `Debug` that prints it, and nothing here writes it anywhere.
#[derive(Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(transparent)]
pub struct OncePassword(String);

impl OncePassword {
    /// The password as it is shown.
    #[must_use]
    pub fn shown(password: &str) -> Self {
        Self(password.to_owned())
    }

    /// The password itself.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for OncePassword {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str("OncePassword(withheld)")
    }
}

/// What resetting another administrator of the media server came to. Answered on the command
/// line alone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct AdministratorReset {
    /// Whose account.
    pub name: String,
    /// Their new password, to pass on: it is not shown again. Absent on a rehearsal.
    #[schemars(transform = lemonfiber_error::withheld::secret)]
    pub password: Option<OncePassword>,
    /// Whether this gave the account the administrator's right back, which an earlier reset
    /// that was cut off had left owing.
    pub restored: bool,
    /// Where they were signed out and where not.
    pub signed_out: Vec<ResetSignedOut>,
    /// Whether this is what would come of it, nothing having been changed.
    pub rehearsed: bool,
}

#[cfg(test)]
mod tests {
    use super::OncePassword;

    #[test]
    fn a_debug_print_holds_no_password() {
        let password = OncePassword::shown("the-new-one");
        assert_eq!(password.as_str(), "the-new-one");
        assert!(!format!("{password:?}").contains("the-new-one"));
    }
}
