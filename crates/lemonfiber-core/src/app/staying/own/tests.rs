use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use lemonfiber_contract::adapter::{UPSTREAM_FILE, UPSTREAM_PASSWORD};
use lemonfiber_fixtures::http::{Answer, Fake};

use super::{own_secured, Secured, Unsecured};
use crate::app::targets::hosted;
use crate::app::Ctx;
use crate::config::Settings;
use crate::ports::http::{Http, Request, Response, Unreachable};
use crate::ports::service::Signed;
use crate::test_support::{a_context, env_at, media};

/// The password lemonfiber holds for its own account.
const HELD: &str = "held-now";

/// The media server, and what its adapter was left to sign in with each time its
/// administrator's password was asked to be replaced.
struct Watched {
    server: Arc<Fake>,
    credential: PathBuf,
    found: Mutex<Vec<Option<String>>>,
}

#[async_trait]
impl Http for Watched {
    async fn send(&self, request: &Request) -> Result<Response, Unreachable> {
        if request
            .url
            .ends_with(media::identity("replace_admin_password"))
        {
            if let Ok(mut found) = self.found.lock() {
                found.push(handed(&self.credential));
            }
        }
        self.server.send(request).await
    }
}

/// The password the credential at `path` holds.
fn handed(path: &std::path::Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let held: serde_json::Value = serde_json::from_str(&text).ok()?;
    held.get(UPSTREAM_PASSWORD)?.as_str().map(str::to_owned)
}

/// What a sign-in is answered: whether it opened.
fn signed(opened: bool) -> Answer {
    let signed = opened.then(|| Signed {
        id: "own".to_owned(),
        token: "a-token".to_owned(),
    });
    media::answered(&signed)
}

/// What came of it on one machine.
struct Came {
    of: Result<Secured, Unsecured>,
    /// Every password signed in with, in order.
    tried: Vec<String>,
    /// Every password the account was to be given.
    replaced: Vec<String>,
    /// What the adapter was left to sign in with when it was asked to.
    found: Vec<Option<String>>,
    /// What it is left with.
    left: Option<String>,
    /// What lemonfiber holds afterwards.
    held: Option<String>,
}

/// Secure the account on a machine that holds a password for it where `holds`, whose server
/// answers its sign-ins with `signs` in turn and a replacement with `replacing`.
async fn came(name: &str, holds: bool, signs: Vec<Answer>, replacing: Answer) -> Came {
    let env_file = env_at(name, "a-password");
    let stack = env_file.with_file_name("data").join("stack");
    let ctx = a_context()
        .engine(Arc::new(media::running()))
        .settings(Settings {
            env_file: Some(env_file.to_path_buf()),
            stack_dir: Some(stack.clone()),
            ..Settings::default()
        })
        .holding(env_file)
        .build();
    media::moved_in(&ctx);
    let server = Fake::by_path_in_turn(vec![
        (media::identity("whoever"), signs),
        (media::identity("replace_admin_password"), vec![replacing]),
    ]);
    let credential = crate::plugin::configuration(&stack, media::ADAPTER).join(UPSTREAM_FILE);
    let watched = Arc::new(Watched {
        server: Arc::clone(&server),
        credential: credential.clone(),
        found: Mutex::new(Vec::new()),
    });
    let ctx: Ctx = ctx.with_http(Arc::clone(&watched) as Arc<dyn Http>);
    let Ok(manifest) = ctx.stack.manifest() else {
        unreachable!("the stack has a manifest")
    };
    let Some(own) = hosted(&ctx, &manifest) else {
        unreachable!("the machine hosts a media server")
    };
    assert!(!holds || own.record_password(&ctx, HELD).is_ok());

    let of = own_secured(&ctx, &manifest).await;

    let words = |operation: &str, field: &str| {
        media::asked(&server.requests(), operation)
            .iter()
            .filter_map(|asked| asked.get(field)?.as_str().map(str::to_owned))
            .collect()
    };
    Came {
        of,
        tried: words("whoever", "password"),
        replaced: words("replace_admin_password", "replacement"),
        found: watched
            .found
            .lock()
            .map(|found| found.clone())
            .unwrap_or_default(),
        left: handed(&credential),
        held: own.recorded_password(&ctx),
    }
}

/// The account is given the held password signed in without one, opens with that one alone
/// afterwards, and its adapter holds that one again.
#[tokio::test]
async fn an_account_without_a_password_is_given_the_one_held() {
    let signs = vec![signed(false), signed(true), signed(false), signed(true)];
    let came = came("own-given", true, signs, media::answered(&())).await;

    assert_eq!(came.of, Ok(Secured::Given));
    assert_eq!(came.tried, [HELD, "", "", HELD]);
    assert_eq!(came.replaced, [HELD]);
    assert_eq!(came.found, [Some(String::new())]);
    assert_eq!(came.left.as_deref(), Some(HELD));
}

#[tokio::test]
async fn an_account_that_opens_with_the_one_held_is_left_as_it_is() {
    let came = came("own-already", true, vec![signed(true)], media::refusing()).await;

    assert_eq!(came.of, Ok(Secured::Already));
    assert_eq!(came.tried, [HELD]);
    assert!(came.replaced.is_empty());
    assert_eq!(came.left.as_deref(), Some(HELD));
}

/// Where none is held, one is made and kept before the account is given it.
#[tokio::test]
async fn an_account_no_password_is_held_for_is_given_a_new_one() {
    let signs = vec![signed(true), signed(false), signed(true)];
    let came = came("own-made", false, signs, media::answered(&())).await;

    assert_eq!(came.of, Ok(Secured::Given));
    let held = came.held.unwrap_or_default();
    assert!(!held.is_empty());
    assert_eq!(came.replaced, [held.as_str()]);
    assert_eq!(came.tried, ["", "", held.as_str()]);
    assert_eq!(came.left, Some(held));
}

/// Whatever stops it is said without the password, and the adapter is never left with an empty
/// one.
#[tokio::test]
async fn what_stops_it_is_said_and_the_adapter_holds_the_password_again() {
    let done = || media::answered(&());
    let refused = || Answer::reply(502, &format!("{{\"why\":\"{HELD} was not taken\"}}"));
    for (name, signs, replacing, said) in [
        (
            "own-neither",
            vec![signed(false), signed(false)],
            done(),
            "neither with the password",
        ),
        (
            "own-unsaid",
            vec![media::refusing()],
            done(),
            "did not say which password",
        ),
        (
            "own-untaken",
            vec![signed(false), signed(true)],
            refused(),
            "did not give",
        ),
        (
            "own-still-open",
            vec![signed(false), signed(true), signed(true)],
            done(),
            "still opens",
        ),
        (
            "own-other",
            vec![signed(false), signed(true), signed(false), signed(false)],
            done(),
            "does not open",
        ),
    ] {
        let came = came(name, true, signs, replacing).await;

        let why = came.of.err().map(Unsecured::why).unwrap_or_default();
        assert!(why.contains(said), "{name}: {why}");
        assert!(!why.contains(HELD), "{name}: {why}");
        assert_eq!(came.left.as_deref(), Some(HELD), "{name}");
    }
}
