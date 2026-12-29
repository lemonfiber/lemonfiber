//! The arguments a service's image is started with, held to constants within bounds.

use super::super::{LONGEST_ARG, MOST_ARGS};
use super::*;

fn args_wrong(args: &[String]) -> Vec<String> {
    let none = NONE;
    let mut started = plain(&none);
    started.args = Some(args);
    wrong(&started)
}

#[test]
fn constant_arguments_within_the_limits_break_nothing() {
    for args in [
        vec!["sync".to_owned()],
        vec!["sync".to_owned(); MOST_ARGS],
        vec!["a".repeat(LONGEST_ARG)],
    ] {
        assert_eq!(args_wrong(&args), Vec::<String>::new(), "{args:?}");
    }
}

#[test]
fn no_arguments_or_too_many_are_refused_naming_the_field() {
    assert_eq!(
        args_wrong(&[]),
        [
            "service jellyfin.args: is empty; a service told nothing to run leaves args out and \
          runs its image's own command"
        ]
    );
    assert_eq!(
        args_wrong(&vec!["sync".to_owned(); MOST_ARGS + 1]),
        [format!(
            "service jellyfin.args: holds {} entries, and a service is started with at most \
             {MOST_ARGS}",
            MOST_ARGS + 1
        )]
    );
}

#[test]
fn an_empty_long_substituting_or_controlling_argument_is_refused_naming_the_entry() {
    let long = "a".repeat(LONGEST_ARG + 1);
    for (arg, why) in [
        (String::new(), "is empty".to_owned()),
        (
            long.clone(),
            format!(
                "is {} characters long, and an argument holds at most {LONGEST_ARG}",
                LONGEST_ARG + 1
            ),
        ),
        (
            "${HOME}".to_owned(),
            "names a substitution, and an argument is a constant written as itself".to_owned(),
        ),
        (
            "{{secret:password}}".to_owned(),
            "names a substitution, and an argument is a constant written as itself".to_owned(),
        ),
        (
            "sync\n--x".to_owned(),
            "holds a control character".to_owned(),
        ),
    ] {
        assert_eq!(
            args_wrong(&["sync".to_owned(), arg.clone()]),
            [format!("service jellyfin.args[1]: {arg:?} {why}")]
        );
    }
}
