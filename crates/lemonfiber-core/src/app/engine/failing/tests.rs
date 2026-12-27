use super::{said, LAST};
use crate::ports::process::Output;
use crate::test_support::a_context;

/// What a command ending with `status` wrote.
fn output(status: i32, stdout: &str, stderr: &str) -> Output {
    Output {
        status: Some(status),
        stdout: stdout.to_owned(),
        stderr: stderr.to_owned(),
    }
}

#[test]
fn a_command_that_failed_is_said_by_the_last_lines_it_wrote() {
    let ctx = a_context().build();
    let many: String = (0..LAST + 5)
        .map(|line| format!("line {line}\n\n"))
        .collect();

    let last = said(&ctx, &output(1, "", &many)).unwrap_or_default();

    assert_eq!(last.lines().count(), LAST);
    assert_eq!(last.lines().next(), Some("line 5"));
    assert_eq!(
        said(&ctx, &output(1, "on standard output", " \n")).as_deref(),
        Some("on standard output")
    );
}

#[test]
fn a_command_that_succeeded_or_wrote_nothing_is_not_said() {
    let ctx = a_context().build();
    assert_eq!(said(&ctx, &output(0, "", "Container door Started")), None);
    assert_eq!(said(&ctx, &output(1, "", "")), None);
}
