//! What a source is read for.

/// What a source is read for, once it is a directory this run can read.
#[derive(Debug, Clone, Copy)]
pub(super) enum Errand<'a> {
    /// Installing it.
    Install {
        /// Who the operator names as signing its images.
        signers: &'a [crate::plugin::Signer],
    },
    /// Putting it on in place of the version of this plugin installed now.
    Update {
        /// The plugin's id, which the source has to hold.
        plugin: &'a str,
        /// Who the operator names as signing its images.
        signers: &'a [crate::plugin::Signer],
    },
}

impl<'a> Errand<'a> {
    /// Who the operator names as signing the plugin's images.
    pub(super) const fn signers(self) -> &'a [crate::plugin::Signer] {
        match self {
            Self::Install { signers } | Self::Update { signers, .. } => signers,
        }
    }

    /// This errand with none of the signers the operator named, for a plugin the
    /// catalogue or the bundle vouches for.
    pub(super) const fn unsigned(self) -> Self {
        match self {
            Self::Install { .. } => Self::Install { signers: &[] },
            Self::Update { plugin, .. } => Self::Update {
                plugin,
                signers: &[],
            },
        }
    }
}
