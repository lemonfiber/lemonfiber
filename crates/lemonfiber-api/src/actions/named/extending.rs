//! The acts on what extends the stack: installing, updating, removing and proving a plugin,
//! running one of its demand recipes, ending a grant of a credential to one or giving one it
//! waits for, replacing the
//! certificate the media server presents to every holder of a media server credential, and
//! choosing which service fills a capability.
//!
//! Apart from the table that names them for the reason the quality choice is: nine rows
//! reading fields no other row reads, where a missing subject is the only thing any of
//! them can refuse. Whether a source holds a plugin, whether the plugin named is
//! installed, whether a service can fill a capability and whether the offer still
//! stands are the core's answers.
//!
//! **The yes is the offer.** Each takes the name its reading answered with and none
//! takes `confirm`, so the only way to reach the write is through the run that said
//! what it would do. Each value a recipe would carry elsewhere is approved in a list of
//! its own beside the offer.

use lemonfiber_core::app::plugins::{Asked, Consent, Inputs};
use lemonfiber_core::app::{
    Asking, Command, Connecting, Filling, Leaving, Linking, Owning, SigningIn,
};
use lemonfiber_core::plugin::Source;

use super::{filled, Arguments, Handed, Refused};

/// Every act on what extends the stack.
const ABOUT: [&str; 14] = [
    "plugin-install",
    "plugin-update",
    "plugin-remove",
    "plugin-prove",
    "plugin-run",
    "credentials-revoke",
    "credentials-grant",
    "internal-certificate-replace",
    "wiring-fill",
    "media-server-connect",
    "media-server-address",
    "media-server-let-in",
    "media-server-folder",
    "media-server-disconnect",
];

/// Whether this action is about a plugin or what fills a capability.
pub(super) fn about_extending(action: &str) -> bool {
    ABOUT.contains(&action)
}

/// What the action asks of a media server the operator runs themselves.
fn owning(action: &str, given: Arguments) -> Result<Command, Refused> {
    let needs = |argument: &str| Refused::Missing {
        action: action.to_owned(),
        argument: argument.to_owned(),
    };
    let asked = match action {
        "media-server-connect" | "media-server-address" => {
            let connecting = Connecting {
                address: filled(given.address).ok_or_else(|| needs("address"))?,
                household: filled(given.household_address),
                certificate: filled(given.certificate),
                agreement: filled(given.offer),
                agree_start_over: given.agree_start_over.unwrap_or(false),
            };
            if action == "media-server-connect" {
                Owning::Connect(connecting)
            } else {
                Owning::Move(connecting)
            }
        }
        "media-server-let-in" => Owning::LetIn(match (filled(given.name), given.server_password) {
            (None, None) => None,
            (Some(name), Some(Handed(password))) => Some(SigningIn { name, password }),
            (Some(_), None) => return Err(needs("server_password")),
            (None, Some(_)) => return Err(needs("name")),
        }),
        "media-server-folder" => {
            Owning::Folder(filled(given.folder_there).ok_or_else(|| needs("folder_there"))?)
        }
        _ => Owning::Disconnect(Leaving {
            remove: given.names,
            forget: given.forget.unwrap_or(false),
            agreement: filled(given.offer),
            agree_start_over: given.agree_start_over.unwrap_or(false),
        }),
    };
    Ok(Command::Wiring(Linking::Own(asked)))
}

/// What the action asks the core for, or why it asks nothing.
///
/// # Errors
///
/// Where the plugin, the source, the capability or the service the action needs was
/// not named.
pub(super) fn asked_for(action: &str, given: Arguments) -> Result<Command, Refused> {
    if action.starts_with("media-server-") {
        return owning(action, given);
    }
    let Arguments {
        plugin,
        recipe,
        source,
        signers,
        credential,
        capability,
        service,
        reason,
        offer,
        approved,
        declined,
        inputs,
        ..
    } = given;
    let needs = |argument: &str| Refused::Missing {
        action: action.to_owned(),
        argument: argument.to_owned(),
    };
    let agreement = filled(offer);
    if action == "internal-certificate-replace" {
        return Ok(Command::Credentials(Asking::Rotate {
            credential: Asking::INTERNAL_CERTIFICATE.to_owned(),
            agreement,
        }));
    }
    if action == "credentials-revoke" {
        return Ok(Command::Credentials(Asking::Revoke {
            plugin: filled(plugin).ok_or_else(|| needs("plugin"))?,
            credential: filled(credential).ok_or_else(|| needs("credential"))?,
            agreement,
        }));
    }
    if action == "credentials-grant" {
        return Ok(Command::Credentials(Asking::Grant {
            plugin: filled(plugin).ok_or_else(|| needs("plugin"))?,
            credential: filled(credential).ok_or_else(|| needs("credential"))?,
            agreement,
        }));
    }
    if action == "wiring-fill" {
        // Both halves are required, and nothing here decides anything about either:
        // whether the service can fill the capability is the core's answer.
        return Ok(Command::Wiring(Linking::Fill(Filling {
            capability: capability.ok_or_else(|| needs("capability"))?,
            service: service.ok_or_else(|| needs("service"))?,
            reason,
            agreement,
        })));
    }
    let consent = Consent {
        agreement,
        approved,
        declined,
        inputs: supplied(inputs)?,
    };
    let source = filled(source).map(|written| Source::named(&written));
    let plugin = filled(plugin);
    let asked = match action {
        "plugin-install" => Asked::Install {
            source: source.ok_or_else(|| needs("source"))?,
            signers,
            consent,
        },
        "plugin-update" => Asked::Update {
            plugin: plugin.ok_or_else(|| needs("plugin"))?,
            source: source.ok_or_else(|| needs("source"))?,
            signers,
            consent,
        },
        "plugin-prove" => Asked::Prove {
            plugin: plugin.ok_or_else(|| needs("plugin"))?,
            consent,
        },
        "plugin-run" => Asked::Run {
            plugin: plugin.ok_or_else(|| needs("plugin"))?,
            recipe: filled(recipe).ok_or_else(|| needs("recipe"))?,
            consent,
        },
        _ => Asked::Remove {
            plugin: plugin.ok_or_else(|| needs("plugin"))?,
            consent,
        },
    };
    Ok(Command::Plugins(asked))
}

/// The values supplied for recipes' inputs, each written `name=value`.
///
/// # Errors
///
/// Where one is written without its `=`, said without repeating what was written,
/// since what follows a name may be a secret.
fn supplied(written: Vec<Handed>) -> Result<Inputs, Refused> {
    let written: Vec<String> = written.into_iter().map(|Handed(value)| value).collect();
    Inputs::written(&written).ok_or_else(|| Refused::Unrecognised {
        argument: "inputs".to_owned(),
        offered: "an input is written as its name, \"=\", and its value, and one was written \
                  without the \"=\""
            .to_owned(),
    })
}
