use super::{Environment, Failure, Local, Progress, Runner};

fn argv(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|part| (*part).to_owned()).collect()
}

/// Drain a stream into its lines and its final exit status.
async fn drain(runner: &Local, parts: &[&str]) -> (Vec<String>, Option<i32>) {
    let Ok(mut stream) = runner.stream(&argv(parts)).await else {
        return (Vec::new(), None);
    };
    let mut lines = Vec::new();
    let mut status = None;
    while let Some(event) = stream.recv().await {
        match event {
            Progress::Line(line) => lines.push(line),
            Progress::Ended(code) => status = code,
        }
    }
    (lines, status)
}

#[tokio::test]
async fn streams_a_programs_lines_then_its_exit() {
    // Both streams are read: a line to stdout and one to stderr, then a clean
    // exit. Order between the two is not asserted — only that both arrive.
    let (mut lines, status) = drain(
        &Local,
        &["sh", "-c", "printf 'out\\n'; printf 'err\\n' >&2"],
    )
    .await;
    lines.sort();
    assert_eq!(lines, vec!["err".to_owned(), "out".to_owned()]);
    assert_eq!(status, Some(0));
}

#[tokio::test]
async fn draining_a_program_that_cannot_start_yields_nothing() {
    let (lines, status) = drain(&Local, &["lemonfiber-no-such-program"]).await;
    assert!(lines.is_empty());
    assert_eq!(status, None);
}

#[tokio::test]
async fn a_non_zero_exit_arrives_on_the_stream_not_as_an_error() {
    let (_, status) = drain(&Local, &["sh", "-c", "exit 3"]).await;
    assert_eq!(
        status,
        Some(3),
        "the failed run's status still reaches the reader"
    );
}

#[tokio::test]
async fn streaming_a_missing_program_is_distinguished_from_a_broken_one() {
    let result = Local.stream(&argv(&["lemonfiber-no-such-program"])).await;
    assert!(matches!(result, Err(Failure::NotFound { .. })));
}

#[tokio::test]
async fn streaming_something_that_cannot_be_spawned_is_unusable_not_missing() {
    // A directory is present but not executable, so spawning it fails with a
    // reason other than "not found".
    let result = Local.stream(&argv(&["/"])).await;
    assert!(matches!(result, Err(Failure::Unusable { .. })));
}

#[tokio::test]
async fn streaming_nothing_is_refused_rather_than_spawned() {
    assert!(matches!(
        Local.stream(&[]).await,
        Err(Failure::Unusable { .. })
    ));
}

#[tokio::test]
async fn collects_what_a_program_wrote_and_how_it_exited() {
    let spoken = Local
        .run(&argv(&["echo", "hello"]))
        .await
        .map(|output| (output.succeeded(), output.stdout.trim().to_owned()))
        .ok();
    assert_eq!(spoken, Some((true, "hello".to_owned())));
}

#[tokio::test]
async fn a_non_zero_exit_is_a_result_rather_than_an_error() {
    let outcome = Local
        .run(&argv(&["false"]))
        .await
        .map(|output| output.succeeded())
        .ok();
    assert_eq!(outcome, Some(false), "a failed program still ran");
}

#[tokio::test]
async fn a_missing_program_is_distinguished_from_a_broken_one() {
    let result = Local
        .run(&argv(&["lemonfiber-no-such-program-exists"]))
        .await;
    assert!(matches!(result, Err(Failure::NotFound { .. })));
}

#[tokio::test]
async fn an_empty_argument_vector_is_refused_rather_than_spawned() {
    assert!(matches!(
        Local.run(&[]).await,
        Err(Failure::Unusable { .. })
    ));
}

/// A program that outlasts the bound is stopped, and the run ends without an exit
/// status rather than waiting for as long as the program chooses.
#[tokio::test(start_paused = true)]
async fn a_program_that_outlasts_the_bound_is_stopped() {
    let outcome = Local
        .run(&argv(&["sh", "-c", "sleep 30"]))
        .await
        .map(|output| output.status)
        .ok();
    assert_eq!(outcome, Some(None), "stopped, so there is no exit status");
}

/// A streamed program that outlasts the bound is stopped as a run is, and its stream
/// ends without an exit status.
#[tokio::test(start_paused = true)]
async fn a_streamed_program_that_outlasts_the_bound_is_stopped() {
    let (_, status) = drain(&Local, &["sh", "-c", "sleep 30"]).await;
    assert_eq!(status, None, "stopped, so there is no exit status");
}

/// Whether the process `pid` names is still there to be signalled.
fn alive(pid: &str) -> bool {
    std::process::Command::new("kill")
        .args(["-0", pid])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// A stream whose reader goes away takes the program with it.
///
/// Work ended part-way drops what it was reading, and a start or a pull nobody is
/// waiting on any more must not go on changing the stack behind everybody's back.
#[tokio::test]
async fn a_stream_whose_reader_goes_away_takes_the_program_with_it() {
    let Ok(mut stream) = Local
        .stream(&argv(&["sh", "-c", "echo $$; exec sleep 30"]))
        .await
    else {
        unreachable!("sh is on every machine this runs on");
    };
    let pid = match stream.recv().await {
        Some(Progress::Line(pid)) => pid,
        other => unreachable!("the program says its pid first: {other:?}"),
    };
    assert!(alive(&pid), "the program is running while it is read");

    drop(stream);
    let mut gone = false;
    for _ in 0..100 {
        if !alive(&pid) {
            gone = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert!(gone, "the program was stopped once nobody was reading it");
}

/// A program given an environment reads what that sets and what it passes on of this run's, and
/// nothing else of this run's.
#[tokio::test]
async fn a_run_with_an_environment_reads_nothing_else_of_this_runs() {
    let said = "printf '%s|%s|%s' \"$LEMONFIBER_PROBE\" \"${PATH:+passed}\" \"$CARGO_PKG_NAME\"";
    assert!(std::env::var_os("CARGO_PKG_NAME").is_some());
    let ran = Local
        .run_with(
            &argv(&["sh", "-c", said]),
            &Environment {
                set: vec![("LEMONFIBER_PROBE".to_owned(), "set".to_owned())],
                passed: vec!["PATH", "LEMONFIBER_NOWHERE_SET"],
            },
        )
        .await
        .map(|output| output.stdout);
    assert_eq!(ran.ok().as_deref(), Some("set|passed|"));
}

/// A run given up on takes its child with it, rather than leaving it running.
#[tokio::test]
async fn a_run_given_up_on_ends_its_child() {
    let marker = std::env::temp_dir().join(format!("lemonfiber-kill-{}", std::process::id()));
    let _ = std::fs::remove_file(&marker);
    let script = format!("sleep 1; touch {}", marker.display());
    let given_up = tokio::time::timeout(
        std::time::Duration::from_millis(100),
        Local.run(&argv(&["sh", "-c", &script])),
    )
    .await;
    assert!(given_up.is_err());
    tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
    assert!(!marker.exists());
}

mod bridging {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

    use super::super::{bridged, Bridged, Failure};
    use super::argv;

    fn spawned(script: &str) -> Option<Bridged> {
        bridged(&argv(&["sh", "-c", script])).ok()
    }

    async fn read_out(stream: Option<Bridged>) -> Result<String, String> {
        let Some(mut stream) = stream else {
            return Err("it did not start".to_owned());
        };
        let mut out = String::new();
        stream
            .read_to_string(&mut out)
            .await
            .map_err(|error| error.to_string())?;
        let mut more = [0_u8; 8];
        match stream.read(&mut more).await {
            Ok(0) => Ok(out),
            other => Err(format!("a stream that ended read on: {other:?}")),
        }
    }

    #[tokio::test]
    async fn what_is_written_reaches_the_program_and_what_it_says_comes_back() {
        let mut stream = spawned("read line; printf '%s' \"$line\"");
        if let Some(stream) = stream.as_mut() {
            assert!(stream.write_all(b"hello\n").await.is_ok());
            assert!(stream.flush().await.is_ok());
        }
        assert_eq!(read_out(stream).await, Ok("hello".to_owned()));
    }

    #[tokio::test]
    async fn a_program_that_ends_badly_says_why_and_withholds_what_it_must() {
        let said = read_out(spawned(
            "echo 'password: hunter2' >&2; echo 'no route to nas' >&2; exit 3",
        ))
        .await;
        let said = said.err().unwrap_or_default();
        assert!(said.starts_with("sh ended with exit status: 3: "), "{said}");
        assert!(said.contains("no route to nas"), "{said}");
        assert!(!said.contains("hunter2"), "{said}");
    }

    #[tokio::test]
    async fn a_program_that_ends_badly_in_silence_is_named_with_its_status() {
        assert_eq!(
            read_out(spawned("exit 4")).await,
            Err("sh ended with exit status: 4".to_owned())
        );
    }

    #[tokio::test]
    async fn a_program_that_closes_its_output_and_runs_on_is_given_up_on() {
        assert_eq!(
            read_out(spawned("exec 1>&-; sleep 30")).await,
            Err("sh closed its output and gave no exit status within 5 seconds".to_owned())
        );
    }

    #[tokio::test]
    async fn nothing_is_written_once_the_input_is_shut() {
        let stream = spawned("cat > /dev/null");
        assert!(stream.is_some(), "sh did not start");
        let Some(mut stream) = stream else {
            return;
        };
        assert!(stream.shutdown().await.is_ok());
        assert!(stream.shutdown().await.is_ok());
        let written = stream.write(b"late").await.map_err(|error| error.kind());
        assert_eq!(written, Err(std::io::ErrorKind::BrokenPipe));
        let flushed = stream.flush().await.map_err(|error| error.kind());
        assert_eq!(flushed, Err(std::io::ErrorKind::BrokenPipe));
        assert_eq!(read_out(Some(stream)).await, Ok(String::new()));
    }

    #[tokio::test]
    async fn a_program_that_is_not_there_or_not_named_is_refused() {
        assert!(matches!(
            bridged(&argv(&["lemonfiber-no-such-program"])),
            Err(Failure::NotFound { program }) if program == "lemonfiber-no-such-program"
        ));
        assert!(matches!(
            bridged(&[]),
            Err(Failure::Unusable { reason, .. }) if reason == "no program was given"
        ));
    }
}
