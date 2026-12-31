//! A media server the operator runs themselves, on a terminal.

use lemonfiber_core::model::{
    ConnectedServer, ConnectionFolder, ConnectionLeaving, ConnectionMaking, ConnectionReport,
    ConnectionStanding, FolderSight,
};

use super::Lines;

/// How it stands, and what comes next.
pub(super) fn connection(report: &ConnectionReport) -> Lines {
    let mut lines = Lines::default();
    let Some(server) = &report.server else {
        if let Some(leaving) = &report.leaving {
            lines.put("Your own media server is no longer connected.");
            lines.extend(taken_out(leaving));
        }
        lines.put("The stack uses the media server lemonfiber runs.");
        lines.extend(unwired(report));
        lines.put("  Connect one of your own with: lemonfiber media-server connect <address>");
        return lines;
    };
    lines.put(headed(report.standing, server));
    lines.extend(shown(server));
    if let Some(leaving) = &report.leaving {
        lines.extend(left(leaving, report.agreement.is_some()));
        lines.extend(meanwhile(report));
        lines.extend(starting_over(report));
        lines.extend(next(report));
        return lines;
    }
    if report.standing == ConnectionStanding::Returning {
        lines.extend(meanwhile(report));
        lines.extend(next(report));
        return lines;
    }
    lines.put(match report.standing {
        ConnectionStanding::Connected | ConnectionStanding::Moving => {
            "What lemonfiber makes there:"
        }
        _ => "What lemonfiber will make there:",
    });
    for making in &report.makes {
        lines.put(format!("  {}", made(making)));
    }
    if !report.reads.is_empty() {
        lines.put("What lemonfiber asks there about its media folders:");
    }
    for read in &report.reads {
        lines.put(format!("  {read}"));
    }
    if !report.folders.is_empty() {
        lines.put("lemonfiber's media folders:");
    }
    for one in &report.folders {
        lines.put(format!("  {}", folder(one)));
    }
    if let Some(ours) = &report.replaces {
        lines.put(format!("{ours}, which lemonfiber runs, stops being used."));
    }
    lines.extend(meanwhile(report));
    lines.extend(starting_over(report));
    if let Some(said) = &report.guessing_said {
        lines.put(said.clone());
    }
    lines.extend(next(report));
    lines
}

/// What nobody in the household can do meanwhile.
fn meanwhile(report: &ConnectionReport) -> Lines {
    let mut lines = Lines::default();
    if let Some(said) = &report.meanwhile {
        lines.put(said.clone());
    }
    lines
}

/// What is forgotten where the request service starts over.
fn starting_over(report: &ConnectionReport) -> Lines {
    let mut lines = Lines::default();
    if let Some(over) = &report.starts_over {
        lines.put(format!(
            "{over} starts over: every request, everybody it knows and the settings you made in \
             it are forgotten, what is asked before it does too. Everybody is invited again. \
             lemonfiber makes a backup first, and changes nothing if that fails; it makes \
             another just before {over} starts over."
        ));
    }
    lines
}

/// How many connections beside it are left to be made.
fn unwired(report: &ConnectionReport) -> Lines {
    let mut lines = Lines::default();
    if report.unwired > 0 {
        lines.put(format!(
            "  {} connections beside it are not made yet; make them with: lemonfiber seed",
            report.unwired
        ));
    }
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
        ConnectionStanding::Leaving => {
            format!("{name} is still connected.")
        }
        ConnectionStanding::HalfLeft => {
            format!("{name} is being disconnected, and that is not finished.")
        }
        ConnectionStanding::Returning => format!(
            "{name} is disconnected, and the media server lemonfiber runs does not stand in its \
             place yet."
        ),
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
        lines.put("  It runs on the computer lemonfiber runs on.");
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
    }
}

/// Whether the server sees `folder`, and what to do where it does not.
pub(super) fn folder(folder: &ConnectionFolder) -> String {
    let path = &folder.path;
    match folder.seen {
        FolderSight::Seen if folder.libraries.is_empty() => {
            format!(
                "{path}: your server sees it, and no library there reads it{}",
                folder.as_written()
            )
        }
        FolderSight::Seen => format!(
            "{path}: your server sees it, read by {}",
            folder.libraries.join(", ")
        ),
        FolderSight::NotSeen => format!(
            "{path}: your server does not see it at {}. If it knows lemonfiber's media folder \
             under another path, say which: lemonfiber media-server folder <path>",
            folder.there
        ),
        FolderSight::Empty => format!(
            "{path}: it holds no file yet, so it can't be told whether your server sees it. The \
             first one shows up there once your server looks for new files itself"
        ),
        FolderSight::NotAsked => {
            format!("{path}: your server was not asked, or did not answer")
        }
    }
}

/// What leaving it takes out where that is `offered`, and what is there still.
fn left(leaving: &ConnectionLeaving, offered: bool) -> Lines {
    let mut lines = Lines::default();
    if offered {
        lines.put(if leaving.account.is_none() && leaving.left.is_empty() {
            "Nothing was made there. The stack goes back to the media server lemonfiber runs."
        } else if leaving.account.is_none() {
            "It never let lemonfiber in. The stack goes back to the media server lemonfiber runs."
        } else if leaving.forgets {
            "It does not answer, so all of this stays there:"
        } else {
            "What lemonfiber takes out of it:"
        });
        for key in &leaving.keys {
            lines.put(format!("  the key {key}"));
        }
        for person in leaving.people.iter().filter(|person| !person.stays) {
            lines.put(format!("  the account of {}", person.name));
        }
        if let Some(account) = &leaving.account {
            lines.put(format!("  its own account, {account}"));
        }
    }
    lines.extend(taken_out(leaving));
    lines
}

/// Who keeps their account, what is there still, and what the server keeps of it.
fn taken_out(leaving: &ConnectionLeaving) -> Lines {
    let mut lines = Lines::default();
    let staying: Vec<&str> = leaving
        .people
        .iter()
        .filter(|person| person.stays)
        .map(|person| person.name.as_str())
        .collect();
    if !staying.is_empty() {
        lines.put(format!(
            "  These people keep their account there: {}",
            staying.join(", ")
        ));
    }
    for one in &leaving.left {
        lines.put(format!("  Still there: {}. {}", one.what, one.why));
    }
    if leaving.account.is_some() {
        lines.put("  The server's own log keeps its lines about lemonfiber.");
    }
    lines
}

/// What the operator does next.
fn next(report: &ConnectionReport) -> Lines {
    let mut lines = Lines::default();
    if let Some(offer) = &report.agreement {
        lines.put(format!(
            "  Agree by running this again with: --offer {offer}{}",
            if report.starts_over.is_some() {
                " --agree-start-over"
            } else {
                ""
            }
        ));
    }
    if let Some(code) = &report.code {
        let until = report
            .code_ends
            .map_or_else(String::new, |ends| format!(" (until {})", ends.said()));
        lines.put(format!(
            "  Approve this code at your server, signed in as its administrator: {code}{until}"
        ));
        lines.put("  Then run: lemonfiber media-server let-in");
    } else if letting_in(report.standing) {
        lines.put("  Once you approved the code, run: lemonfiber media-server let-in");
        lines.put("  Or sign in once: lemonfiber media-server let-in --name <your administrator>");
    }
    if report.agreement.is_none()
        && matches!(
            report.standing,
            ConnectionStanding::HalfLeft | ConnectionStanding::Returning
        )
    {
        lines.put("  Finish it with: lemonfiber media-server disconnect");
    }
    lines.extend(unwired(report));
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
