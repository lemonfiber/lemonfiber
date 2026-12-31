use std::path::{Path, PathBuf};
use std::sync::Arc;

use lemonfiber_fixtures::remembering::Remembering;
use lemonfiber_fixtures::stopping::Leaving;

use super::{UnendedCheck, CHECK};
use crate::app::engine::LOCKFILE;
use crate::doctor::{Check as _, Verdict};
use crate::ports::process::Survivor;
use crate::test_support::a_context;

#[tokio::test]
async fn a_stack_nothing_was_left_running_of_passes() {
    let found = UnendedCheck::new(a_context().build()).run().await;
    assert!(
        matches!(found.as_slice(), [one] if one.check == CHECK
            && matches!(one.verdict, Verdict::Pass { .. })),
        "{found:?}"
    );
}

#[tokio::test]
async fn what_was_left_running_is_a_warning_that_names_it() {
    let left = Survivor {
        pid: 41,
        started: 7,
        name: "docker-compose".to_owned(),
        booted: 3,
    };
    let files = Remembering::default();
    files.put(
        &Path::new("/config").join(LOCKFILE),
        "12\n34\nup\nleft 41 7 3 docker-compose",
    );
    let mut ctx = a_context()
        .runner(Arc::new(Leaving::these(&[left])))
        .build()
        .with_filesystem(Arc::new(files));
    ctx.settings.env_file = Some(PathBuf::from("/config/.env"));

    let found = UnendedCheck::new(ctx).run().await;

    assert!(
        matches!(found.as_slice(), [one] if matches!(&one.verdict, Verdict::Warn(problem)
            if problem.summary.contains("docker-compose (process 41)"))),
        "{found:?}"
    );
}
