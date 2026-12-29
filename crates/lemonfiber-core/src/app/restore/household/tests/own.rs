use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::support::Recording;

use super::{answered, bea, is_alone, stands, Household, Machine, AGAIN};
use crate::app::engine;
use crate::app::targets::{hosted, record_secret, MediaServer};
use crate::ports::http::{Http, Request, Response, Unreachable};
use crate::ports::service::{Opening, Signed};
use crate::test_support::media;

/// The password held for lemonfiber's own account, which its account in the backup has not.
const HELD: &str = "in-force-now";

/// What the media server says to the one held, the one before it and none, then to none and the
/// one held once that account was given it.
const GIVEN: [bool; 5] = [false, false, true, false, true];

/// The media server, and how often something was started where anybody reaches it before each
/// sign-in and each change of its administrator's password.
struct Watched {
    server: Arc<Fake>,
    runner: Arc<Recording>,
    open: Mutex<Vec<usize>>,
}

#[async_trait]
impl Http for Watched {
    async fn send(&self, request: &Request) -> Result<Response, Unreachable> {
        let asks = |operation| request.url.ends_with(media::identity(operation));
        if asks("whoever") || asks("replace_admin_password") {
            if let Ok(mut open) = self.open.lock() {
                open.push(opened(&self.runner));
            }
        }
        self.server.send(request).await
    }
}

/// How often `runner` started something where anybody reaches it.
fn opened(runner: &Recording) -> usize {
    let ran = runner.seen().into_iter();
    ran.filter(|argv| argv.iter().any(|word| word == "up") && !is_alone(argv))
        .count()
}

/// A machine whose backup holds lemonfiber's own account without a password, whose media server
/// says `taken` to each sign-in in turn and `set` to each change of that password in turn.
fn machine(name: &str, taken: &[bool], set: Vec<Answer>) -> (Machine, Arc<Watched>) {
    let house = Household::new();
    let told = vec![
        answered(&house.now),
        answered(&house.now),
        answered(&house.then),
    ];
    let mut machine = Machine::answering(name, told.clone(), false);
    let setting = server(&machine).setting;
    assert!(record_secret(&machine.ctx, &setting, HELD, "test").is_ok());
    let signs = |is_taken: &bool| {
        media::answered(&is_taken.then(|| Signed {
            id: "own".to_owned(),
            token: "token".to_owned(),
        }))
    };
    let mut routes = media::household(&[], &bea(), &[]);
    routes.retain(|(path, _)| *path != media::identity("household"));
    routes.push((media::identity("household"), told));
    routes.push((
        media::identity("whoever"),
        taken.iter().map(signs).collect(),
    ));
    routes.push((media::identity("replace_admin_password"), set));
    let tried = media::identity("opens_without_password");
    routes.push((tried, vec![media::answered(&Opening::Asks)]));
    machine.http = Fake::by_path_in_turn(routes);
    let watched = Arc::new(Watched {
        server: Arc::clone(&machine.http),
        runner: Arc::clone(&machine.runner),
        open: Mutex::new(Vec::new()),
    });
    machine.ctx = machine.ctx.with_http(Arc::clone(&watched) as Arc<dyn Http>);
    (machine, watched)
}

/// The media server of `machine`.
fn server(machine: &Machine) -> MediaServer {
    let manifest = machine.ctx.stack.manifest().ok();
    let server = manifest.and_then(|manifest| hosted(&machine.ctx, &manifest));
    server.unwrap_or_else(|| unreachable!("the machine has a media server"))
}

/// Start the stack of `machine`.
async fn started(machine: &Machine) {
    let up = crate::stack::compose::Action::Up;
    let _ = engine::lifecycle(&machine.ctx, &["library".to_owned()], &up).await;
}

/// Every password signed in with, in order.
fn tried(machine: &Machine) -> Vec<String> {
    media::asked(&machine.http.requests(), "whoever")
        .iter()
        .filter_map(|asked| Some(asked.get("password")?.as_str()?.to_owned()))
        .collect()
}

/// Nobody but this machine reaches the media server before lemonfiber's own account was seen to
/// open with the password held and no longer without one.
#[tokio::test(start_paused = true)]
async fn nothing_is_opened_before_lemonfibers_own_account_has_the_password_held() {
    let (machine, watched) = machine("own-given", &GIVEN, vec![media::taken()]);

    let done = machine.restored().await.household;

    assert_eq!(done.household_shut, None);
    let signed_in = tried(&machine);
    assert!(
        signed_in.ends_with(&[String::new(), String::new(), HELD.to_owned()]),
        "{signed_in:?}"
    );
    assert_eq!(opened(&machine.runner), 0, "the restore opened it itself");
    started(&machine).await;
    assert!(opened(&machine.runner) > 0, "nothing was opened at all");
    let open = watched.open.lock().map(|open| open.clone());
    assert_eq!(open.unwrap_or_default(), [0; GIVEN.len() + 1]);
}

/// Where that account cannot be given it, the media server stays where only this machine reaches
/// it, the answer says how it is given one by hand, and the next start looks again first.
#[tokio::test(start_paused = true)]
async fn an_account_that_cannot_be_given_the_password_is_left_to_the_operator_with_every_step() {
    let by_hand = [&GIVEN[..3], &[true, false, true]].concat();
    let refused = vec![Answer::reply(500, "{}")];
    let (machine, _) = machine("own-by-hand", &by_hand, refused);

    let done = machine.restored().await.household;

    let Some(shut) = done.household_shut else {
        unreachable!("the media server is not let out: {done:?}")
    };
    assert!(shut.why.contains("did not give admin"), "{shut:?}");
    let reveal = format!(
        "lemonfiber credentials --reveal {} --confirm",
        server(&machine).setting
    );
    for step in [
        "http://127.0.0.1:",
        "without a password",
        &reveal,
        AGAIN,
        "looks again first",
    ] {
        assert!(shut.remedy.contains(step), "{step}: {shut:?}");
    }
    assert!(stands(&machine.ctx));
    let last = machine.runner.seen().into_iter().next_back();
    assert!(last.is_some_and(|argv| is_alone(&argv)), "it was stopped");
    let before = (tried(&machine).len(), machine.starts().len());

    started(&machine).await;

    assert_eq!(
        tried(&machine).get(before.0).map(String::as_str),
        Some(HELD)
    );
    let after = machine.starts().split_off(before.1);
    assert!(
        after.first().is_some_and(|argv| is_alone(argv)),
        "{after:?}"
    );
    assert!(!stands(&machine.ctx));
}
