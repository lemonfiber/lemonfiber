//! What a service's image is started with, where it is told what to run.

/// The field a service declares it in.
pub(super) const FIELD: &str = "args";

/// The most arguments a service is started with.
pub const MOST_ARGS: usize = 16;

/// The most characters one argument holds.
pub const LONGEST_ARG: usize = 256;

/// Each way `args` is not one to [`MOST_ARGS`] constant strings, each 1 to
/// [`LONGEST_ARG`] characters with no `$`, `{{` or control character, as the entry it
/// names, where it names one, and what.
pub(super) fn unfit_args(args: &[String]) -> Vec<(Option<usize>, String)> {
    let empty = args.is_empty().then(|| {
        (
            None,
            "is empty; a service told nothing to run leaves args out and runs its image's own \
             command"
                .to_owned(),
        )
    });
    let many = (args.len() > MOST_ARGS).then(|| {
        (
            None,
            format!(
                "holds {} entries, and a service is started with at most {MOST_ARGS}",
                args.len()
            ),
        )
    });
    let entries = args
        .iter()
        .enumerate()
        .filter_map(|(at, arg)| unfit(arg).map(|why| (Some(at), format!("{arg:?} {why}"))));
    empty.into_iter().chain(many).chain(entries).collect()
}

/// Why `arg` cannot be handed to an image as a constant, where it cannot.
pub(super) fn unfit(arg: &str) -> Option<String> {
    if arg.is_empty() {
        return Some("is empty".to_owned());
    }
    let length = arg.chars().count();
    if length > LONGEST_ARG {
        return Some(format!(
            "is {length} characters long, and an argument holds at most {LONGEST_ARG}"
        ));
    }
    if arg.contains('$') || arg.contains("{{") {
        return Some(
            "names a substitution, and an argument is a constant written as itself".to_owned(),
        );
    }
    arg.chars()
        .any(char::is_control)
        .then(|| "holds a control character".to_owned())
}
