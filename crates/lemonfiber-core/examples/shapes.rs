//! Writes the privileged shapes lemonfiber writes, and what it writes for each, to stdout.
//!
//! `just shapes` redirects it to the committed artefact, which the image workflow's own
//! table is held to.

fn main() {
    match lemonfiber_core::plugin::shapes() {
        Some(text) => print!("{text}"),
        None => std::process::exit(1),
    }
}
