//! What the services are saying.

use super::*;

/// The lines a log stream carried, in the order it handed them over.
///
/// Shaped like [`heard`] beside it: a closed channel stands in for a stream that
/// could not be opened, so there is no branch here for a test to leave unrun.
async fn spoken(ctx: &Ctx, forms: &[String], query: LogQuery) -> Vec<String> {
    let (closed, silent) = tokio::sync::mpsc::channel(1);
    drop(closed);

    let mut lines = super::super::engine::logs(ctx, forms, &[], query)
        .await
        .unwrap_or(silent);

    let mut seen = Vec::new();
    while let Some(line) = lines.recv().await {
        seen.push(line.line);
    }
    seen
}

/// The services a log stream actually carried lines for.
async fn heard(ctx: &Ctx, forms: &[String], services: &[String]) -> Vec<String> {
    let (closed, silent) = tokio::sync::mpsc::channel(1);
    drop(closed);

    let query = LogQuery::recent(10);
    let mut lines = super::super::engine::logs(ctx, forms, services, query)
        .await
        .unwrap_or(silent);

    let mut seen = Vec::new();
    while let Some(line) = lines.recv().await {
        seen.push(line.service);
    }
    seen.sort();
    seen.dedup();
    seen
}

/// One reader per container means a scrollback arrives in bursts. Read back, it
/// should be one account of what happened rather than three.
#[tokio::test]
async fn a_scrollback_reads_as_one_timeline_rather_than_one_burst_per_service() {
    let engine = Reporting::holding(&LIBRARY, Lifecycle::Running, Health::Healthy)
        .saying_at("jellyfin", "2026-08-21T19:00:03.000000000Z", "third")
        .saying_at("jellyfin", "2026-08-21T19:00:04.000000000Z", "fourth")
        .saying_at("seerr", "2026-08-21T19:00:01.000000000Z", "first")
        .saying_at("seerr", "2026-08-21T19:00:02.000000000Z", "second");

    let said = spoken(
        &watching(engine),
        &["library".to_owned()],
        LogQuery::recent(20),
    )
    .await;

    assert_eq!(
        said,
        ["first", "second", "third", "fourth"],
        "the containers' own stamps decide, not which reader finished first"
    );
}

/// A live stream has nothing to sort against, so it is handed straight back.
#[tokio::test]
async fn following_hands_the_stream_back_as_it_arrives() {
    let engine = Reporting::holding(&LIBRARY, Lifecycle::Running, Health::Healthy)
        .saying_at("jellyfin", "2026-08-21T19:00:09.000000000Z", "later")
        .saying_at("seerr", "2026-08-21T19:00:01.000000000Z", "earlier");

    let said = spoken(
        &watching(engine),
        &["library".to_owned()],
        LogQuery {
            tail: 20,
            follow: true,
        },
    )
    .await;

    assert_eq!(
        said,
        ["later", "earlier"],
        "arrival order is the only order a live stream has"
    );
}

#[tokio::test]
async fn reading_logs_for_a_form_narrows_to_what_that_form_declares() {
    let engine = Reporting::holding(&LIBRARY, Lifecycle::Running, Health::Healthy)
        .saying("jellyfin", "started")
        .saying("sonarr", "also started");
    let ctx = watching(engine);

    assert_eq!(
        heard(&ctx, &["library".to_owned()], &[]).await,
        vec!["jellyfin".to_owned()],
        "a form's log view must not carry another form's output"
    );
}

#[tokio::test]
async fn naming_a_service_narrows_further_still() {
    let engine = Reporting::holding(&LIBRARY, Lifecycle::Running, Health::Healthy)
        .saying("jellyfin", "started")
        .saying("seerr", "also started");
    let ctx = watching(engine);

    assert_eq!(
        heard(&ctx, &["library".to_owned()], &["seerr".to_owned()]).await,
        vec!["seerr".to_owned()]
    );
}

#[tokio::test]
async fn naming_no_form_reads_everything_that_is_saying_anything() {
    let engine = Reporting::holding(&LIBRARY, Lifecycle::Running, Health::Healthy)
        .saying("jellyfin", "started")
        .saying("sonarr", "also started");
    let ctx = watching(engine);

    assert_eq!(
        heard(&ctx, &[], &[]).await,
        vec!["jellyfin".to_owned(), "sonarr".to_owned()]
    );
}

#[tokio::test]
async fn reading_logs_reports_an_engine_it_cannot_see() {
    let ctx = watching(Reporting::absent());
    let query = LogQuery::recent(10);
    let refusal = super::super::engine::logs(&ctx, &[], &[], query)
        .await
        .err()
        .map(|problem| problem.code);
    assert_eq!(
        refusal,
        Some(crate::error::codes::docker::ENGINE_UNREACHABLE)
    );
}

#[tokio::test]
async fn reading_logs_for_a_form_this_stack_does_not_have_is_refused() {
    let ctx = watching(Reporting::default());
    let query = LogQuery::recent(10);
    let refusal = super::super::engine::logs(&ctx, &["telly".to_owned()], &[], query)
        .await
        .err()
        .map(|problem| problem.code);
    assert_eq!(refusal, Some(crate::error::codes::form::NO_SUCH_FORM));
}

#[tokio::test]
async fn reading_logs_from_a_stack_that_cannot_be_read_is_refused() {
    let nowhere = Source::External(std::path::Path::new("/lemonfiber/no/such/stack"));
    let ctx = a_context()
        .engine(Arc::new(Reporting::default()))
        .over(nowhere)
        .build();
    let query = LogQuery::recent(10);
    assert_eq!(
        super::super::engine::logs(&ctx, &[], &[], query)
            .await
            .err()
            .map(|problem| problem.code),
        Some(crate::error::codes::stack::STACK_UNREADABLE)
    );
}

/// Reading the logs through the dispatcher hands every line to the narrator as it
/// arrives, in the timeline's order, and answers with how many there were.
#[tokio::test]
async fn reading_logs_through_dispatch_says_each_line_and_counts_them() {
    let engine = Reporting::holding(&LIBRARY, Lifecycle::Running, Health::Healthy)
        .saying_at("seerr", "2026-08-21T19:00:02.000000000Z", "second")
        .saying_at("jellyfin", "2026-08-21T19:00:01.000000000Z", "first");
    let listening = Arc::new(lemonfiber_fixtures::heard::Heard::default());
    let ctx =
        watching(engine).with_narrator(Arc::clone(&listening) as Arc<dyn crate::ports::Narrator>);

    let read = super::super::dispatch(
        Command::Logs(crate::app::ReadingLogs {
            forms: vec!["library".to_owned()],
            services: Vec::new(),
            tail: 20,
            follow: false,
        }),
        &ctx,
    )
    .await;

    assert_eq!(read, Ok(Outcome::Logs(crate::app::LogsReport { lines: 2 })));
    assert_eq!(listening.log_lines(), ["first", "second"]);
}

/// **A line of the logs is never read with a value the secret store holds in it**, by whoever
/// reads them, following or not.
#[tokio::test]
async fn a_value_the_store_holds_is_withheld_from_every_line_read() {
    let dir = lemonfiber_fixtures::scratch::Scratch::new("logs-withheld");
    let env = dir.join(".env");
    let value = ["kept", "for", "the", "store"].concat();
    for follow in [false, true] {
        let engine = Reporting::holding(&LIBRARY, Lifecycle::Running, Health::Healthy)
            .saying("jellyfin", &format!("signed in with {value} at last"));
        let listening = Arc::new(lemonfiber_fixtures::heard::Heard::default());
        let mut ctx = watching(engine)
            .with_narrator(Arc::clone(&listening) as Arc<dyn crate::ports::Narrator>);
        ctx.settings.env_file = Some(env.clone());
        let store = crate::settings::secrets_at(&ctx).unwrap_or_default();
        assert!(crate::settings::lapsing(&store, "server:key", &value, 1).is_ok());

        let read = super::super::dispatch(
            Command::Logs(crate::app::ReadingLogs {
                forms: Vec::new(),
                services: vec!["jellyfin".to_owned()],
                tail: 20,
                follow,
            }),
            &ctx,
        )
        .await;

        assert_eq!(read, Ok(Outcome::Logs(crate::app::LogsReport { lines: 1 })));
        assert_eq!(listening.log_lines(), ["signed in with <withheld> at last"]);
    }
}

/// **A log whose secrets cannot be hidden says so to its reader**, before the lines it
/// withholds.
#[tokio::test]
async fn a_log_read_without_the_secrets_to_hide_says_that_its_lines_are_withheld() {
    let dir = lemonfiber_fixtures::scratch::Scratch::new("logs-unread");
    assert!(std::fs::create_dir_all(dir.join(crate::config::paths::SECRETS)).is_ok());
    let engine = Reporting::holding(&LIBRARY, Lifecycle::Running, Health::Healthy)
        .saying("jellyfin", "a line it wrote");
    let listening = Arc::new(lemonfiber_fixtures::heard::Heard::default());
    let mut ctx =
        watching(engine).with_narrator(Arc::clone(&listening) as Arc<dyn crate::ports::Narrator>);
    ctx.settings.env_file = Some(dir.join(".env"));

    let read = super::super::dispatch(
        Command::Logs(crate::app::ReadingLogs {
            forms: Vec::new(),
            services: vec!["jellyfin".to_owned()],
            tail: 20,
            follow: false,
        }),
        &ctx,
    )
    .await;

    assert_eq!(read, Ok(Outcome::Logs(crate::app::LogsReport { lines: 1 })));
    assert_eq!(
        listening.log_lines(),
        [
            "the lines are withheld: the secrets to hide could not be read",
            "<withheld>"
        ]
    );
}

/// **A secret stored while a log is followed is withheld from what follows.**
#[tokio::test]
async fn a_secret_stored_mid_follow_is_withheld_from_the_lines_after_it() {
    let dir = lemonfiber_fixtures::scratch::Scratch::new("logs-mid-follow");
    let engine = Reporting::holding(&LIBRARY, Lifecycle::Running, Health::Healthy)
        .saying("jellyfin", "starting")
        .saying("jellyfin", "signed in with stored-mid-follow");
    let mut ctx = watching(engine);
    ctx.settings.env_file = Some(dir.join(".env"));
    let store = crate::settings::secrets_at(&ctx).unwrap_or_default();
    let heard = Arc::new(lemonfiber_fixtures::heard::Heard::heeding(move || {
        assert!(crate::settings::lapsing(&store, "server:key", "stored-mid-follow", 1).is_ok());
    }));
    let ctx = ctx.with_narrator(heard.clone());

    let read = super::super::dispatch(
        Command::Logs(crate::app::ReadingLogs {
            forms: Vec::new(),
            services: vec!["jellyfin".to_owned()],
            tail: 20,
            follow: true,
        }),
        &ctx,
    )
    .await;

    assert_eq!(read, Ok(Outcome::Logs(crate::app::LogsReport { lines: 2 })));
    assert_eq!(heard.log_lines(), ["starting", "signed in with <withheld>"]);
}

/// **A secret replaced between the opening of a follow and its first line is withheld from that
/// line**, though the store holds another by then.
#[tokio::test]
async fn a_value_replaced_before_the_first_line_of_a_follow_is_withheld_from_it() {
    /// A reader whose listening replaces the secret, before any line is handed on.
    struct Replacing(std::path::PathBuf, lemonfiber_fixtures::heard::Heard);

    #[async_trait::async_trait]
    impl crate::ports::Narrator for Replacing {
        async fn say(&self, _said: &str) {}

        async fn logs_opened(&self) {
            assert!(crate::settings::lapsing(&self.0, "server:key", "the-later-one", 2).is_ok());
        }

        async fn logged(&self, line: &crate::ports::docker::LogLine) {
            crate::ports::Narrator::logged(&self.1, line).await;
        }
    }

    let dir = lemonfiber_fixtures::scratch::Scratch::new("logs-replaced");
    let engine = Reporting::holding(&LIBRARY, Lifecycle::Running, Health::Healthy)
        .saying("jellyfin", "refused the-earlier-one, took the-later-one");
    let mut ctx = watching(engine);
    ctx.settings.env_file = Some(dir.join(".env"));
    let store = crate::settings::secrets_at(&ctx).unwrap_or_default();
    assert!(crate::settings::lapsing(&store, "server:key", "the-earlier-one", 1).is_ok());
    let replacing = Arc::new(Replacing(
        store,
        lemonfiber_fixtures::heard::Heard::default(),
    ));
    let ctx = ctx.with_narrator(replacing.clone());

    let read = super::super::dispatch(
        Command::Logs(crate::app::ReadingLogs {
            forms: Vec::new(),
            services: vec!["jellyfin".to_owned()],
            tail: 20,
            follow: true,
        }),
        &ctx,
    )
    .await;

    assert_eq!(read, Ok(Outcome::Logs(crate::app::LogsReport { lines: 1 })));
    assert_eq!(
        replacing.1.log_lines(),
        ["refused <withheld>, took <withheld>"]
    );
}
