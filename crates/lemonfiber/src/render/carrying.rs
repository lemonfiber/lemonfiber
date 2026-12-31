//! What became of the files services kept in volumes nobody named, and how to clear the old
//! copies up.

use lemonfiber_core::bytes::humanize;
use lemonfiber_core::model::{Carried, CarriedOver, LeftOut, Spared};

use super::Lines;

/// How many links left out are named one by one.
const NAMED: usize = 5;

/// What was carried over, what was not and why, and which volume may go once it was looked at.
pub(super) fn said(over: &CarriedOver) -> Lines {
    let mut lines = Lines::default();
    for one in &over.outside {
        lines.put(format!(
            "LOOK AT THIS: {} has files in the Docker volume {} that are not in {}, which holds \
             others. They were not copied, and the volume is as it was.",
            one.service, one.volume, one.to
        ));
        let beside = format!("{}-from-volume", one.to);
        lines.put(copying(&one.volume, &beside));
    }
    for one in &over.left {
        lines.put(format!(
            "{}: its files stay in the Docker volume {}, which only Docker lists from now on.",
            one.service, one.volume
        ));
        if !one.to.is_empty() {
            lines.put(copying(&one.volume, &one.to));
        }
    }
    for one in &over.carried {
        lines.put(format!(
            "{}: {} files ({}) were copied to {}.",
            one.service,
            one.files,
            humanize(one.bytes),
            one.to
        ));
        lines.put(format!(
            "  The old copy is still in the Docker volume {}. Look whether everything is there, \
             then remove that one volume: docker volume rm {}",
            one.volume, one.volume
        ));
        lines.put("  Do not use docker volume prune for it: that takes other volumes along.");
        if one.unread {
            lines.put(format!(
                "  They are kept there, but this version of {} does not read them.",
                one.service
            ));
        }
        if let Some(aside) = &one.aside {
            lines.put(format!(
                "  An earlier copy, made before {} went on in the volume, was kept as {aside}.",
                one.service
            ));
        }
        if !one.links.is_empty() {
            lines.put(links(one));
        }
    }
    for one in &over.uncarried {
        lines.put(format!(
            "{}: its files could not be copied out of its Docker volume, so it was left as it \
             was: {}.",
            one.service, one.why
        ));
        lines.put(format!("  {}.", one.remedy));
    }
    lines.extend(left_out(&over.left_out));
    for one in &over.lost {
        lines.put(format!(
            "{}: the Docker volume {} it kept files in is gone, so nothing could be copied to {}.",
            one.service, one.volume, one.to
        ));
    }
    for one in &over.adrift {
        lines.put(format!(
            "The Docker volume {} holds {} files ({}) and no container has it. Whose they were \
             cannot be told; {} is empty, so they may belong there.",
            one.volume,
            one.files,
            humanize(one.bytes),
            one.empty.join(", ")
        ));
        for to in &one.empty {
            lines.put(copying(&one.volume, to));
        }
    }
    if over.unasked {
        lines.put(
            "Docker could not be reached, so nothing says whether services kept files in volumes \
             without a name. Once it runs, docker volume ls --filter dangling=true lists the \
             volumes no container has.",
        );
    }
    lines
}

/// How to copy what `volume` holds to the directory `to` by hand.
fn copying(volume: &str, to: &str) -> String {
    format!(
        "  To copy them out: docker run --rm -v {volume}:/from:ro -v {}:/to alpine cp -a /from/. \
         /to/",
        lemonfiber_platform::shell::typed(to, lemonfiber_core::platform::HOST_OS)
    )
}

/// Each service a start left out, or as it was, with what it waits for.
pub(super) fn left_out(left: &[LeftOut]) -> Lines {
    let mut lines = Lines::default();
    if left.is_empty() {
        return lines;
    }
    lines.spaced("Left out, or left as they were, so that no file is lost:");
    for one in left {
        lines.put(format!("  {}", one.said()));
    }
    lines
}

/// Each directory people put things in that stays.
pub(super) fn spared(directories: &[Spared]) -> Lines {
    let mut lines = Lines::default();
    for one in directories {
        lines.put(format!(
            "{} stays, since people put what is in it there: {} files ({}). Remove it by hand \
             if nobody wants it any more.",
            one.at,
            one.files,
            humanize(one.bytes)
        ));
    }
    lines
}

/// Which links of `one` were left out.
fn links(one: &Carried) -> String {
    let named: Vec<&str> = one.links.iter().take(NAMED).map(String::as_str).collect();
    let more = one.links.len().saturating_sub(NAMED);
    let more = if more == 0 {
        String::new()
    } else {
        format!(" and {more} more")
    };
    format!(
        "  Links are not copied. Left out: {} ({}{more}).",
        one.links.len(),
        named.join(", ")
    )
}

#[cfg(test)]
mod tests;
