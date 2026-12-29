//! A media server the operator runs themselves, on a terminal.

use lemonfiber_core::connecting::guessing_said;
use lemonfiber_core::model::{
    ConnectedServer, ConnectionMaking, ConnectionReport, ConnectionStanding,
};

use super::Lines;

/// How it stands, and what comes next.
pub(super) fn connection(report: &ConnectionReport) -> Lines {
    let mut lines = Lines::default();
    let Some(server) = &report.server else {
        lines.put("The stack uses the media server lemonfiber runs.");
        lines.put("  Connect one of your own with: lemonfiber media-server connect <address>");
        return lines;
    };
    lines.put(headed(report.standing, server));
    lines.extend(shown(server));
    lines.put(match report.standing {
        ConnectionStanding::Connected | ConnectionStanding::Moving => {
            "What lemonfiber makes there:"
        }
        _ => "What lemonfiber will make there:",
    });
    for making in &report.makes {
        lines.put(format!("  {}", made(making)));
    }
    if let Some(guessing) = report.guessing {
        lines.put(guessing_said(guessing));
    }
    lines.extend(next(report));
    lines
}

/// The first line: which server, and how it stands.
fn headed(standing: ConnectionStanding, server: &ConnectedServer) -> String {
    let name = &server.name;
    match standing {
        ConnectionStanding::None | ConnectionStanding::Connected => {
            format!("Your own media server {name} is connected.")
        }
        ConnectionStanding::Offered => {
            format!("{name} can be connected. Nothing was changed yet.")
        }
        ConnectionStanding::Moving => {
            format!("{name} answers at that address too. Nothing was changed yet.")
        }
        ConnectionStanding::Waiting => format!("{name} has not let lemonfiber in yet."),
        ConnectionStanding::Lapsed => {
            format!("The code for {name} was not approved in time.")
        }
        ConnectionStanding::NotTheirs => {
            format!("{name} did not take that name and password.")
        }
        ConnectionStanding::NoAdministrator => {
            format!("That account may not make accounts at {name}; an administrator's is needed.")
        }
    }
}

/// Where the server is.
fn shown(server: &ConnectedServer) -> Lines {
    let mut lines = Lines::default();
    lines.put(format!("  Address: {}", server.address));
    if let Some(household) = &server.household {
        lines.put(format!("  The household opens: {household}"));
    }
    lines.put(format!("  Version: {}", server.version));
    if let Some(certificate) = &server.certificate {
        lines.put(format!("  Certificate you agreed to: {certificate}"));
    }
    if server.on_this_machine {
        lines.put("  It runs on this computer.");
    }
    lines
}

/// One thing lemonfiber makes there.
fn made(making: &ConnectionMaking) -> String {
    match making {
        ConnectionMaking::Account { name } => {
            format!("an account of its own, {name}, which manages the server")
        }
        ConnectionMaking::Keys { ending } => {
            format!("a key for each part that talks to it, each name ending in {ending}")
        }
        ConnectionMaking::People => "an account for each person, once you invite them".to_owned(),
        ConnectionMaking::Library => "a library, only when you ask for one".to_owned(),
    }
}

/// What the operator does next.
fn next(report: &ConnectionReport) -> Lines {
    let mut lines = Lines::default();
    if let Some(offer) = &report.agreement {
        lines.put(format!(
            "  Agree by running this again with: --offer {offer}"
        ));
    }
    if let Some(code) = &report.code {
        lines.put(format!(
            "  Approve this code at your server, signed in as its administrator: {code}"
        ));
        lines.put("  Then run: lemonfiber media-server let-in");
    } else if letting_in(report.standing) {
        lines.put("  Once you approved the code, run: lemonfiber media-server let-in");
        lines.put("  Or sign in once: lemonfiber media-server let-in --name <your administrator>");
    }
    if report.unwired > 0 {
        lines.put(format!(
            "  {} connections beside it are not made yet; make them with: lemonfiber seed",
            report.unwired
        ));
    }
    lines
}

/// Whether its owner still has to let lemonfiber in.
const fn letting_in(standing: ConnectionStanding) -> bool {
    matches!(
        standing,
        ConnectionStanding::Waiting
            | ConnectionStanding::Lapsed
            | ConnectionStanding::NotTheirs
            | ConnectionStanding::NoAdministrator
    )
}

#[cfg(test)]
mod tests;
