//! The words that extend the stack: installing, updating, removing, proving and running a
//! plugin, browsing what the catalogue offers, and the documents an author reads.

use lemonfiber_core::app::Command;
use lemonfiber_core::app::plugins::{Asked as Plugins, Consent, Inputs};

use super::Under;
use crate::exit::USAGE;
use crate::say::complain;
use lemonfiber::cli::{Given, PluginCommand};

/// Which door this word goes through, and the value it goes through it as.
///
/// The three published documents answer the same on a machine with nothing installed as
/// on one running everything, and are printed as they were published; every other word
/// is a command and goes where every other verb goes.
///
/// # Errors
///
/// Where a value for a recipe's input is written without its `=`, said without
/// repeating what was written, since what follows a name may be a secret.
pub(crate) fn plugin(read: PluginCommand) -> Result<Under, u8> {
    let asked = match read {
        PluginCommand::Install {
            source,
            offer,
            approved,
            declined,
            inputs,
            keys,
        } => Plugins::Install {
            source: lemonfiber_core::plugin::Source::named(&source),
            signers: signers(&keys)?,
            consent: Consent {
                declined,
                ..consented(offer, approved, &inputs)?
            },
        },
        PluginCommand::Installed => Plugins::Installed,
        PluginCommand::Remove {
            plugin,
            offer,
            leave_volumes,
        } => Plugins::Remove {
            plugin,
            consent: consented(offer, Vec::new(), &[])?,
            leaves_volumes: leave_volumes,
        },
        PluginCommand::Prove { plugin, offer } => Plugins::Prove {
            plugin,
            consent: consented(offer, Vec::new(), &[])?,
        },
        PluginCommand::Run {
            plugin,
            recipe,
            offer,
            approved,
            inputs,
        } => Plugins::Run {
            plugin,
            recipe,
            consent: consented(offer, approved, &inputs)?,
        },
        PluginCommand::Update {
            plugin,
            source,
            offer,
            approved,
            declined,
            inputs,
            keys,
        } => Plugins::Update {
            source: lemonfiber_core::plugin::Source::updating(&plugin, source.as_deref()),
            plugin,
            signers: signers(&keys)?,
            consent: Consent {
                declined,
                ..consented(offer, approved, &inputs)?
            },
        },
        PluginCommand::Authoring(read) => return Ok(crate::authoring::authored(read)),
        PluginCommand::Catalogue => return Ok(Under::Dispatched(Command::PluginCatalogue)),
    };
    Ok(Under::Dispatched(Command::Plugins(asked)))
}

/// The yes an act on a plugin was given: the offer it answers, what it approves, and
/// the values given for its recipes' inputs, refused as [`given`] refuses.
fn consented(
    agreement: Option<String>,
    approved: Vec<String>,
    inputs: &[Given],
) -> Result<Consent, u8> {
    Ok(Consent {
        agreement,
        approved,
        declined: Vec::new(),
        inputs: given(inputs)?,
    })
}

/// The keys named with `--key`, each read as the PEM it holds.
///
/// # Errors
///
/// Where one cannot be read, naming it and why.
fn signers(keys: &[std::path::PathBuf]) -> Result<Vec<lemonfiber_core::plugin::Signer>, u8> {
    keys.iter()
        .map(|key| {
            std::fs::read_to_string(key)
                .map(|pem| lemonfiber_core::plugin::Signer::Pem { pem })
                .map_err(|unread| {
                    complain!(
                        "error: the key {} could not be read: {unread}",
                        key.display()
                    );
                    USAGE
                })
        })
        .collect()
}

/// The values given for recipes' inputs with `--input`.
///
/// # Errors
///
/// Where one is written without its `=`, said without repeating it.
fn given(written: &[Given]) -> Result<Inputs, u8> {
    let written: Vec<String> = written.iter().map(|Given(value)| value.clone()).collect();
    Inputs::written(&written).ok_or_else(|| {
        complain!(
            "error: an --input is written as the input's name, `=`, and its value, and one \
             was written without the `=`"
        );
        USAGE
    })
}
