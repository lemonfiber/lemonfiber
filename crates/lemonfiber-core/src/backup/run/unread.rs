//! The refusals for a capture that could not find and read what it has to hold, each with
//! its own way out.

use crate::backup::{Part, Ran};
use crate::error::codes::backup::NOT_READ;
use crate::error::{Problem, Remedy, State};
use crate::ports::docker::Unmoved;

/// What each of them says of the capture.
const NOTHING_WRITTEN: &str = "A backup without these files would look like one that holds \
                               them, so nothing was written.";

/// The refusal for each of `gone` not being there, with the way out for `first`, which
/// `ran` says has run.
pub(super) fn gone(first: &Part, ran: &Ran, gone: &[(&Part, &Ran)]) -> Problem {
    let named: Vec<String> = gone
        .iter()
        .map(|(one, _)| {
            format!(
                "{} is not there: {}",
                one.item.label,
                one.item.source.display()
            )
        })
        .collect();
    let service = first.service.as_deref().unwrap_or_default();
    let (way, ways) = match ran {
        Ran::Recorded => (
            Remedy::new("Start it, so its image is fetched and its directory is made")
                .with_detail(format!("lemonfiber up --service {service}")),
            vec![
                Remedy::new("Or leave it out of what is started: name every form but its own")
                    .with_detail("lemonfiber switch <form>"),
            ],
        ),
        Ran::Contained { id, recorded } => {
            let mut ways = vec![Remedy::new(
                "Where they are gone for good, start it once, so its directory is made: it begins \
                 anew, and later backups hold only what it writes from then on",
            )
            .with_detail(format!("lemonfiber up --service {service}"))];
            if !recorded {
                ways.push(
                    Remedy::new("Or remove its container, where you no longer run it")
                        .with_detail(format!("docker rm {id}")),
                );
            }
            (
                Remedy::new("Where its files lie somewhere else, put them back where named below"),
                ways,
            )
        }
        Ran::Theirs => (
            Remedy::new("Put back what is named below, or mount the disk it is on"),
            vec![Remedy::new(
                "Where it is gone for good, start the service that mounts it once from its own \
                 setup, or remove that service's container with docker rm",
            )],
        ),
    };
    refused(
        "Files a backup has to hold are not where they are looked for",
        "Something that has run here keeps its files in a directory that is not there.",
        way,
        ways,
    )
    .with_detail(named.join("; "))
}

/// The refusal for something that is there and could not be read, as `why` says.
pub(super) fn shut(why: &str) -> Problem {
    refused(
        "Files a backup has to hold could not be read",
        "What is named below is there and could not be read, or is a link that leads to \
         nothing a backup can read.",
        Remedy::new(
            "Where access was refused, let the user lemonfiber runs as read it: the owner \
             is named below",
        ),
        vec![Remedy::new(
            "Where it is a link, mount or put back what it points at, or put the files \
             themselves in its place",
        )],
    )
    .with_detail(why.to_owned())
}

/// The refusal for files of `service` the engine did not hand over, as `why` says.
pub(super) fn unhanded(service: &str, why: &Unmoved) -> Problem {
    refused(
        "Files a backup has to hold could not be read",
        "A service's files are read through Docker, whoever owns them, and it did not hand \
         them over.",
        Remedy::new("Check that Docker answers, then try again").with_detail("docker info"),
        Vec::new(),
    )
    .with_detail(format!("{service}: {why}"))
}

/// A refusal saying `summary` and `why`, with `first` and each of `ways` out in order.
fn refused(summary: &str, why: &str, first: Remedy, ways: Vec<Remedy>) -> Problem {
    ways.into_iter().fold(
        Problem::new(NOT_READ, summary, format!("{why} {NOTHING_WRITTEN}"), first)
            .in_state(State::Guided),
        Problem::or_try,
    )
}
