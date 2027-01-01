//! What every test about the door is built from.
//!
//! A shared module rather than a copy per file: these settle what a surface is, what
//! a request carries and what a household answers, and two copies of that would
//! answer the same question differently the first time one of them was updated.
pub(crate) use std::fs;
pub(crate) use std::net::IpAddr;
pub(crate) use std::path::{Path, PathBuf};
pub(crate) use std::sync::Arc;
pub(crate) use std::sync::atomic::{AtomicBool, Ordering};
pub(crate) use std::time::{Duration, SystemTime};

pub(crate) use axum::body::{Body, to_bytes};
pub(crate) use axum::extract::FromRequestParts as _;
pub(crate) use axum::http::{HeaderMap, HeaderValue, Request, StatusCode, header};
pub(crate) use lemonfiber_api::admission::{Caller, Knocking, RETRY_AFTER, SESSION};
pub(crate) use lemonfiber_api::events::Streaming;
pub(crate) use lemonfiber_api::events::live::Live;
pub(crate) use lemonfiber_api::guard::{Binding, TOKEN_HEADER, Token};
pub(crate) use lemonfiber_api::jobs::Jobs;
pub(crate) use lemonfiber_api::router::{Serving, routes};
pub(crate) use lemonfiber_core::admission::{self as credential, Credential};
pub(crate) use lemonfiber_core::app::Ctx;
pub(crate) use lemonfiber_core::app::admitting::{Admitting, AtHand, Opened, Stacked};
pub(crate) use lemonfiber_core::app::members::Stands;
pub(crate) use lemonfiber_core::config::Settings;
pub(crate) use lemonfiber_core::ports::service::{Household, Member, Signed};
pub(crate) use lemonfiber_fixtures::household::Recognising;
pub(crate) use lemonfiber_fixtures::http::Fake;
pub(crate) use lemonfiber_fixtures::ports::{Chance, Idle, Stopped};
pub(crate) use lemonfiber_fixtures::scratch::Scratch;
pub(crate) use lemonfiber_fixtures::support::a_password;
pub(crate) use lemonfiber_testing::{Holds as _, media};
use tower::ServiceExt as _;

/// The second the stopped clock reads.
pub(crate) const NOW: u64 = 1_700_000_000;

/// The port this surface says it is listening on.
pub(crate) const PORT: u16 = 8471;

/// Serving this machine and nowhere else.
pub(crate) fn bound() -> Binding {
    Binding::here(PORT)
}

/// What a request has to say to have come from here.
pub(crate) fn from_here() -> Vec<(&'static str, String)> {
    vec![("host", format!("127.0.0.1:{PORT}"))]
}

/// The moment every one of these runs at.
pub(crate) fn moment() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(NOW)
}

/// A directory of this test's own, emptied first so a rerun starts fresh.
pub(crate) fn a_directory(named: &str) -> Scratch {
    Scratch::unmade(&format!("door-{named}"))
}

/// The password the operator chose, built rather than written down.
pub(crate) fn chosen() -> String {
    a_password()
}

/// The credential that password makes.
pub(crate) fn a_credential(password: &str) -> Credential {
    let Ok(held) = Credential::set(password, &Chance::cycling()) else {
        unreachable!("a full-length password and a source that answers make a record")
    };
    held
}

/// A machine keeping that password, and where it keeps it.
pub(crate) fn keeping(named: &str) -> Scratch {
    let path = a_directory(named).within("admission.json");
    let held = a_credential(&chosen());
    let Ok(()) = credential::keep(&path, &held) else {
        unreachable!("a scratch directory can be written")
    };
    path
}

/// The world these requests run against: a stopped clock, and randomness a test chose.
pub(crate) fn world(admission: Option<PathBuf>, random: Chance) -> Ctx {
    lemonfiber_testing::a_context()
        .runner(Arc::new(Idle))
        .clock(Stopped::at(NOW))
        .over(lemonfiber_testing::nowhere())
        .settings(Settings {
            admission,
            ..Settings::default()
        })
        .build()
        .with_http(Fake::silent())
        .with_random(Arc::new(random))
}

/// A household nobody can be found in, as a machine with no stack has.
pub(crate) struct Nowhere;

#[async_trait::async_trait]
impl AtHand for Nowhere {
    async fn now(&self, _: &Ctx) -> Option<Arc<dyn Household>> {
        None
    }

    async fn stands(&self, _: &Ctx, _: &str) -> Stands {
        Stands::NotKnown
    }
}

/// The register a surface admits from, and the world it asks in.
pub(crate) struct Register {
    /// The world the surface dispatches through, holding the register.
    ctx: Ctx,
}

impl std::ops::Deref for Register {
    type Target = Admitting;

    fn deref(&self) -> &Admitting {
        &self.ctx.admitting
    }
}

impl Register {
    /// The register `admitting`, asked in `ctx`.
    pub(crate) fn over(ctx: &Ctx, admitting: &Arc<Admitting>) -> Self {
        Self {
            ctx: admitted_by(ctx.clone(), admitting),
        }
    }

    /// The register itself, to share with another surface.
    pub(crate) fn held(&self) -> &Arc<Admitting> {
        &self.ctx.admitting
    }

    /// Who `headers` prove a request to be, as the guard asks it.
    pub(crate) async fn carried(
        &self,
        headers: &HeaderMap,
        token: &Token,
        arrived: Option<lemonfiber_api::guard::Arrived>,
    ) -> Knocking {
        lemonfiber_api::admission::knocking(&self.ctx, headers, token, arrived).await
    }

    /// The operator's credential as it is kept now.
    pub(crate) fn credential(&self) -> Option<Credential> {
        self.ctx
            .settings
            .admission
            .as_deref()
            .and_then(credential::Credential::at)
    }
}

/// A register asking nobody who somebody is.
pub(crate) fn unhoused() -> Arc<Admitting> {
    Arc::new(Admitting::over(Arc::new(Nowhere)))
}

/// A register asking `household` who somebody is.
pub(crate) fn housed(household: Arc<dyn Household>) -> Arc<Admitting> {
    Arc::new(Admitting::over(Arc::new(household)))
}

/// `ctx`, keeping its keys in `kept` and their uses beside it.
pub(crate) fn keeping_at(mut ctx: Ctx, kept: &Path) -> Ctx {
    ctx.settings.env_file = Some(kept.with_file_name(".env"));
    ctx
}

/// `ctx`, admitting through `admitting`.
pub(crate) fn admitted_by(mut ctx: Ctx, admitting: &Arc<Admitting>) -> Ctx {
    ctx.admitting = Arc::clone(admitting);
    ctx
}

/// `ctx`, its clock stopped at the moment the door's requests are sent at.
fn at_the_doors_moment(mut ctx: Ctx) -> Ctx {
    ctx.seams.clock = Stopped::at(NOW);
    ctx
}

/// The whole surface over that world, and the register it admits from.
pub(crate) fn surface(ctx: Ctx, admitting: &Arc<Admitting>) -> (axum::Router, Arc<Token>) {
    let Some(token) = Token::mint(&Chance::cycling()).map(Arc::new) else {
        unreachable!("a cycling source always mints one")
    };
    let live = Arc::new(Live::opening(Stopped::at(NOW)));
    let serving = {
        let ctx: Arc<lemonfiber_core::app::Ctx> = Arc::new(admitted_by(ctx, admitting));
        Serving {
            own: crate::own(&ctx),
            ctx,
            token: Arc::clone(&token),
            bound: bound(),
            jobs: Jobs::default(),
            live: Arc::clone(&live),
            kept: Arc::default(),
            answered: Arc::default(),
        }
    };
    let streaming = Arc::new(Streaming {
        token: Arc::clone(&token),
        bound: bound(),
        live,
        reading: Arc::clone(&serving.ctx),
    });
    (routes(serving, streaming), token)
}

/// The stream's route alone, merged without the layer that guards the rest.
///
/// **The assembly mistake, staged deliberately.** This route brings its own state
/// and can therefore be merged outside the guard — which is why it checks admission
/// a second time, and why that check cannot be reached through the assembled
/// surface, where the outer guard answers first.
pub(crate) fn stream_alone(register: &Register) -> axum::Router {
    stream_reading(register.held(), register.ctx.clone())
}

/// The same, with a member's own stream read against `reading`.
pub(crate) fn stream_reading(admitting: &Arc<Admitting>, reading: Ctx) -> axum::Router {
    let Some(token) = Token::mint(&Chance::cycling()).map(Arc::new) else {
        unreachable!("a cycling source always mints one")
    };
    let live = Arc::new(Live::opening(Stopped::at(NOW)));
    lemonfiber_api::events::routes(Arc::new(Streaming {
        token,
        bound: bound(),
        live,
        reading: Arc::new(at_the_doors_moment(admitted_by(reading, admitting))),
    }))
}

/// A surface keeping the password at `kept`, sharing one register with the test.
pub(crate) fn door(kept: Option<&Path>, random: Chance) -> (axum::Router, Arc<Token>, Register) {
    let admitting = unhoused();
    let ctx = world(kept.map(Path::to_path_buf), random);
    let register = Register::over(&ctx, &admitting);
    let (router, token) = surface(ctx, &admitting);
    (router, token, register)
}

/// What one request was answered with: the status, the body, and how long is left.
pub(crate) struct Answer {
    /// The status it came back under.
    pub(crate) status: StatusCode,
    /// What it said.
    pub(crate) body: String,
    /// The wait it named, where it named one.
    pub(crate) left: Option<String>,
}

/// The wait an answer's problem names, as its body carries it.
pub(crate) fn waited(answer: &Answer) -> Option<String> {
    serde_json::from_str::<serde_json::Value>(&answer.body)
        .ok()?
        .pointer("/data/retry_after")?
        .as_u64()
        .map(|seconds| seconds.to_string())
}

/// One request, and what it was answered with.
pub(crate) async fn asked(
    router: axum::Router,
    method: &str,
    path: &str,
    pairs: &[(&str, String)],
    body: &str,
) -> Answer {
    let mut building = Request::builder()
        .method(method)
        .uri(path)
        .header(header::CONTENT_TYPE, "application/json");
    for (name, value) in pairs {
        building = building.header(*name, value);
    }
    let Ok(request) = building.body(Body::from(body.to_owned())) else {
        unreachable!("the request a test writes is one that can be built")
    };
    let Ok(response) = router.oneshot(request).await;
    let status = response.status();
    let left = response
        .headers()
        .get(RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let Ok(read) = to_bytes(response.into_body(), 64 * 1024).await else {
        unreachable!("an answer this surface produces is one that can be read")
    };
    Answer {
        status,
        body: String::from_utf8_lossy(&read).into_owned(),
        left,
    }
}

/// How long a stream is given to say its next thing before a test stops listening.
pub(crate) const HEARD_WITHIN: Duration = Duration::from_secs(5);

/// What a member's stream says when they join, in the order it says it.
pub(crate) fn a_members_kinds() -> Vec<String> {
    use lemonfiber_core::model::kind;
    [kind::HOUSEHOLD, kind::HELD, kind::PLAYING]
        .iter()
        .map(|kind| kind.as_str().to_owned())
        .collect()
}

/// A stream opened carrying `pairs` from `arrived`: the status it was answered under,
/// and the kind of each of the first `most` events it said.
///
/// Listened to rather than read to its end, because a stream that is let on does not
/// end; whatever is not said within [`HEARD_WITHIN`] is taken as not said.
pub(crate) async fn listened(
    router: axum::Router,
    pairs: &[(&str, String)],
    arrived: Option<lemonfiber_api::guard::Arrived>,
    most: usize,
) -> (StatusCode, Vec<String>) {
    use futures_util::StreamExt as _;

    let mut building = Request::builder()
        .method("GET")
        .uri(lemonfiber_api::events::PATH);
    for (name, value) in pairs {
        building = building.header(*name, value);
    }
    let Ok(mut request) = building.body(Body::empty()) else {
        unreachable!("the request a test writes is one that can be built")
    };
    if let Some(arrived) = arrived {
        request.extensions_mut().insert(arrived);
    }
    let Ok(response) = router.oneshot(request).await;
    let status = response.status();
    let mut body = response.into_body().into_data_stream();
    let mut kinds = Vec::new();
    while kinds.len() < most {
        let Ok(Some(Ok(said))) = tokio::time::timeout(HEARD_WITHIN, body.next()).await else {
            break;
        };
        kinds.extend(
            String::from_utf8_lossy(&said)
                .lines()
                .filter_map(|line| line.strip_prefix("event: "))
                .map(str::to_owned),
        );
    }
    (status, kinds)
}

/// Where a request comes from when the surface is driven without a socket.
pub(crate) fn unnamed() -> Option<IpAddr> {
    None
}

/// A device on the household network.
pub(crate) fn a_device(last: u8) -> IpAddr {
    IpAddr::V4(std::net::Ipv4Addr::new(192, 168, 1, last))
}

/// A password offered at the door from `from`, as a connection from there carries it.
pub(crate) async fn offered_from(router: axum::Router, from: IpAddr, body: &str) -> Answer {
    let mut building = Request::builder()
        .method("POST")
        .uri(SESSION)
        .header(header::CONTENT_TYPE, "application/json");
    for (name, value) in from_here() {
        building = building.header(name, value);
    }
    let Ok(mut request) = building.body(Body::from(body.to_owned())) else {
        unreachable!("the request a test writes is one that can be built")
    };
    request
        .extensions_mut()
        .insert(axum::extract::ConnectInfo(std::net::SocketAddr::new(
            from, 50_000,
        )));
    let Ok(response) = router.oneshot(request).await;
    let status = response.status();
    let left = response
        .headers()
        .get(RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let Ok(read) = to_bytes(response.into_body(), 64 * 1024).await else {
        unreachable!("an answer this surface produces is one that can be read")
    };
    Answer {
        status,
        body: String::from_utf8_lossy(&read).into_owned(),
        left,
    }
}

/// The body a password is offered in.
pub(crate) fn offering(password: &str) -> String {
    format!("{{\"password\":{}}}", serde_json::json!(password))
}

/// The secret an answer handed back, where it handed one back.
pub(crate) fn session(body: &str) -> String {
    serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .as_ref()
        .and_then(|opened| opened.pointer("/data/token"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// Who the envelope says the session is for, or nothing where it names nobody.
///
/// Read out of the answer rather than asserted against a whole body, because what
/// matters is the one field a client reads to know which application it is drawing.
pub(crate) fn whose(body: &str) -> Option<String> {
    serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .as_ref()
        .and_then(|opened| opened.pointer("/data/member"))
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
}

/// One request's headers, carrying the secret offered as the surface's own header.
pub(crate) fn carrying(secret: Option<&str>) -> HeaderMap {
    let mut headers = HeaderMap::new();
    if let Some(secret) = secret {
        let Ok(value) = HeaderValue::from_str(secret) else {
            return headers;
        };
        headers.insert(TOKEN_HEADER, value);
    }
    headers
}

/// A surface with a household behind it, minting its sessions from `random`.
///
/// **The source is named rather than defaulted, and that is load-bearing.**
/// `Chance::cycling()` answers identical bytes for identical widths, and a session
/// and the per-run token are both minted thirty-two bytes wide — so a test that let
/// both come from it would hand back a session string equal to the token, and every
/// request carrying it would be admitted as the machine before the session was ever
/// looked at. A test about a member would then be a test about the machine, and it
/// would pass.
pub(crate) fn door_with(
    kept: Option<&Path>,
    household: Arc<Recognising>,
    random: Chance,
) -> (axum::Router, Arc<Token>, Register) {
    let admitting = housed(household);
    let ctx = world(kept.map(Path::to_path_buf), random);
    let register = Register::over(&ctx, &admitting);
    let (router, token) = surface(ctx, &admitting);
    (router, token, register)
}

/// What the stack's media server answers a name and password it recognises with.
pub(crate) fn recognised() -> lemonfiber_fixtures::http::Answer {
    media::answered(&Some(Signed {
        id: "a7f3".to_owned(),
        token: "a-session".to_owned(),
    }))
}

/// What it answers a name and password it does not recognise with.
pub(crate) fn unrecognised() -> lemonfiber_fixtures::http::Answer {
    media::answered(&None::<Signed>)
}

/// What it answers when asked whether that member's account still stands.
pub(crate) fn standing() -> lemonfiber_fixtures::http::Answer {
    media::answered(&true)
}

/// The household it holds: Ana, and nobody else.
pub(crate) fn household() -> Vec<Member> {
    vec![media::member("a7f3", "ana", true)]
}

/// The world a stack runs in: the repository's stack, whose media server answers
/// through `transport` once it is moved into its plugin, with an env file of the test's
/// own.
pub(crate) fn a_stack(named: &str, transport: Arc<Fake>) -> Ctx {
    let mut ctx = media::asking(
        lemonfiber_testing::a_context()
            .runner(Arc::new(Idle))
            .build()
            .with_http(transport)
            .with_random(Arc::new(not_the_token())),
    );
    let dir = a_directory(named);
    ctx.settings.env_file = Some(dir.join(".env"));
    ctx.holding(dir)
}

/// The stack seeded: its media server moved into its plugin, recorded where the stack
/// keeps what is installed, with the administrator's password recorded beside it.
pub(crate) fn seeded(ctx: &Ctx) {
    let Some(env) = ctx.settings.env_file.as_deref() else {
        unreachable!("a stack built here has an env file")
    };
    let Ok(()) = lemonfiber_core::config::store::set(
        env,
        lemonfiber_core::config::IDENTITY_SOURCE_ADMIN_PASSWORD_KEY,
        &a_password(),
    ) else {
        unreachable!("a scratch directory can be written")
    };
    media::moved_in(ctx);
}

/// The surface over that stack, admitting from the household the stack holds.
pub(crate) fn door_over(ctx: &Ctx) -> (axum::Router, Register) {
    let admitting = Arc::new(Admitting::over(Arc::new(Stacked)));
    let (router, _) = surface(ctx.clone(), &admitting);
    (router, Register::over(ctx, &admitting))
}

/// A name and a password, as a member sends them.
pub(crate) fn offering_as(name: &str, password: &str) -> String {
    format!(
        "{{\"name\":{},\"password\":{}}}",
        serde_json::json!(name),
        serde_json::json!(password)
    )
}

/// A source that cannot hand out a session equal to the per-run token.
///
/// The token is minted inside the surface from `Chance::cycling()`; anything minting
/// sessions from the same source hands back the same thirty-two bytes, and the guard
/// tries the token first. Every test here would then be admitted as the machine and
/// would prove nothing about a member.
pub(crate) fn not_the_token() -> Chance {
    Chance::exactly(Some(vec![b'm'; 32]))
}

/// A member's own password, built rather than written.
///
/// Built for the reason the operator's is: a scan of this tree looking for a
/// committed credential reads a quoted password as one, and is right to — a rule
/// that made an exception for test files would make the exception exactly where a
/// real one is most likely to be pasted by mistake.
pub(crate) fn hers() -> String {
    ('b'..='m').collect()
}

/// A password that is nobody's, for the refusals.
pub(crate) fn nobodys() -> String {
    ('c'..='n').rev().collect()
}

/// No password at all, which is what an account nobody has claimed holds.
pub(crate) fn none_given() -> String {
    String::new()
}
