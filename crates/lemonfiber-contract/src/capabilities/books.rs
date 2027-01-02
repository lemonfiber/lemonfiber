//! `books.curate`: what a household member asks a curator of books for.
//!
//! The core asks it for a book, a whole author or a series, found by words in the curator's
//! own catalogue and asked for by the curator's reference for it, and for the root
//! folders and profiles a request is made with. Everything else the curator does it
//! answers over `library.curate`.
//!
//! From minor `1` it is asked to remove a candidate it holds. From minor `2` a candidate
//! says it is approximate where its adapter derived it from what a lookup found of another
//! unit, such as an author from the books found, rather than the curator holding it as
//! itself.
//!
//! From minor `3` it answers where the files are that removing a candidate would delete, and is
//! shown wanting the first candidate its lookup finds and forgetting it again.

use lemonfiber_ports::service::{
    AskedWith, BookAsk, BookCurating, BookUnit, Candidate, Candidates,
};

use super::{FOLDER, NAMED, PROFILE, wanted_and_forgotten, wire};
use crate::conformance::Placeholder;

/// How long a curator asked for a book, an author or a series may take to answer: it
/// fetches the record from the metadata sources it reads before it answers.
pub const REQUEST_DEADLINE: std::time::Duration = std::time::Duration::from_secs(60);

crate::contract! {
    /// `books.curate`: what a member asks a curator of books for.
    pub mod curate = "books.curate" @ 1 holds [
        crate::Held::kept("library", "Everything it holds and wants"),
    ] {
        impl BookCurating {
            /// The page of one unit a term finds, beginning where a page before it said.
            fn lookup(value unit: BookUnit, str term: &str, opt_str after: Option<&str>) -> Candidates where asks = Asked {
                unit: BookUnit::Book,
                term: NAMED.to_owned(),
                after: None,
            };
            /// One candidate of a unit, by the curator's reference for it, or nothing.
            fn candidate(value unit: BookUnit, str reference: &str) -> Option<Candidate> where asks = Asked {
                unit: BookUnit::Book,
                reference: NAMED.to_owned(),
            };
            /// Ask for one candidate, by its unit and the curator's reference for it.
            fn request(refer ask: &BookAsk as BookAsk) -> Candidate where deadline = REQUEST_DEADLINE, asks = Asked {
                ask: BookAsk {
                    unit: BookUnit::Book,
                    reference: NAMED.to_owned(),
                    root_folder: FOLDER.to_owned(),
                    quality_profile: i64::from(PROFILE),
                    search: false,
                },
            };
            /// The units it answers for as it is configured now, and the root folders and
            /// profiles a request may name.
            fn profiles() -> AskedWith where asks = Asked {};
            /// Remove one candidate it holds, by its unit and the curator's reference for it,
            /// with its files.
            fn remove(value unit: BookUnit, str reference: &str) -> () where since = 1, asks = Asked {
                unit: BookUnit::Book,
                reference: NAMED.to_owned(),
            };
            /// Where the files are that removing one candidate would delete, each a file or a
            /// folder that goes whole, by its path as the curator sees it.
            fn files(value unit: BookUnit, str reference: &str) -> Vec<String> where since = 3, asks = Asked {
                unit: BookUnit::Book,
                reference: NAMED.to_owned(),
            };
        }
    }
}

/// `books.curate`, with the steps showing a book wanted and forgotten again: from minor `3` a
/// curator is asked for the first one its lookup finds, in the first folder it says it files
/// into, says that it is asked for, is asked to remove it, and says that it may be asked for.
/// What is shown gone is the curator's want of it: a fresh curator holds no file of it.
#[must_use]
pub fn capability() -> crate::Capability {
    let answered = |operation, pointer| {
        Placeholder::answer(curate::CAPABILITY, curate::MAJOR, operation, pointer).written()
    };
    let reference = answered("lookup", "/found/0/reference");
    let mut asked = curate::capability();
    asked.steps = wanted_and_forgotten(
        wire(&curate::request::Asked {
            ask: BookAsk {
                unit: BookUnit::Book,
                reference: reference.clone(),
                root_folder: answered("profiles", "/root_folders/0"),
                quality_profile: i64::from(PROFILE),
                search: false,
            },
        }),
        &wire(&curate::remove::Asked {
            unit: BookUnit::Book,
            reference,
        }),
    );
    asked
}
