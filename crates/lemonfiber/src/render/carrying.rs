//! What became of the files services kept in volumes nobody named, and how to clear the old
//! copies up.

use lemonfiber_core::model::{Carried, CarriedOver, LeftOut, Spared};
use lemonfiber_words::bytes::humanize;

use super::Lines;

/// How many links left out are named one by one.
const NAMED: usize = 5;

/// What was carried over, what was not and why, and which volume may go once it was looked at.
pub(super) fn said(over: &CarriedOver) -> Lines {
    let mut lines = Lines::default();
    for one in &over.outside {
        lines.put(format!(
            "LOOK AT THIS: {} has files in the Docker volume {} that are not in {}, which is what \
             it uses now. They were not copied, since lemonfiber does not write into a directory \
             that is yours or that holds other files. The volume is as it was.",
            one.service, one.volume, one.to
        ));
        lines.put(format!("  To copy them out: {}", one.copying()));
        lines.put("  Keep the volume until you have checked that you have everything.");
    }
    for one in &over.left {
        lines.put(format!(
            "{}: its files stay in the Docker volume {}, which only Docker lists from now on.",
            one.service, one.volume
        ));
        if !one.beside.is_empty() {
            lines.put(format!("  To copy them out: {}", one.copying()));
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
            "  The old copy is still in the Docker volume {}. Keep it until you have looked whether \
             everything is there, and do not use docker volume prune.",
            one.volume
        ));
        if let Some(index) = &one.lacks {
            lines.put(format!(
                "  LOOK AT THIS: {} finds its files by {index}, which is not among them, so it will \
                 not list them. Put the {index} that belongs to them in {} before you start it, or \
                 add them again in {} itself.",
                one.service, one.to, one.service
            ));
        }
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
            lines.put(format!("  To copy them out: {}", one.copying(to)));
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
        if one.aside {
            lines.put(format!(
                "{} stays: files of {} that were put aside before, {}. Delete it once nothing is \
                 missing.",
                one.at,
                one.service,
                amount(one)
            ));
            continue;
        }
        lines.put(format!(
            "{} stays, since people put what is in it there: {}. Remove it by hand if nobody \
             wants it any more.",
            one.at,
            amount(one)
        ));
    }
    lines
}

/// How much `one` holds.
pub(super) fn amount(one: &Spared) -> String {
    if one.unread {
        "files that could not be counted".to_owned()
    } else {
        format!("{} files ({})", one.files, humanize(one.bytes))
    }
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
