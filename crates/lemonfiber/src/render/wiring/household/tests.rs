use std::sync::Arc;

use lemonfiber_core::app::{dispatch, Command, Ctx, Filling, Linking};
use lemonfiber_core::config::Settings;
use lemonfiber_core::model::{MemberRequests, RequestsLeft};
use lemonfiber_core::ports::docker::{Health, Lifecycle};
use lemonfiber_core::ports::service::{HouseholdRequest, RequestStatus};
use lemonfiber_core::wiring::{Apis, Instead, Unfilled};
use lemonfiber_fixtures::http::Fake;
use lemonfiber_fixtures::support::Reporting;
use lemonfiber_testing::adapted::{answered, declared, path_of, Adapted, PORT};

use super::super::substituted;
use super::super::tests::substituting;

/// The manifest of the plugin `id`: the service `id`, declaring `upstream`, and the adapter in
/// front of it, `<id>-adapter`, answering `capability` and declaring `adapter`; with `rest`
/// after both.
fn manifest(id: &str, capability: &str, [upstream, adapter, rest]: [&str; 3]) -> String {
    let service = |id: &str, declares: &str| {
        format!(
            "[[service]]\nid = \"{id}\"\nname = \"{id}\"\nimage = \"docker.io/example/{id}\"\n\
             digest = \"sha256:{digest}\"\ntag = \"1.0.0\"\ncriticality = \"important\"\n\
             config_path = \"/config\"\n{declares}\n",
            digest = "0".repeat(64),
        )
    };
    format!(
        "schema_version = 1\n[plugin]\nid = \"{id}\"\nname = \"{id}\"\nversion = \"1.0.0\"\n\
         description = \"Does a thing\"\nwithout_it = \"The thing is not done\"\n\
         upstream = \"https://example.com/{id}\"\nlicense = \"MIT\"\nforms = [\"library\"]\n\
         {}{}{rest}",
        service(id, &format!("listens = 8096\n{upstream}")),
        service(
            &format!("{id}-adapter"),
            &format!(
                "listens = {PORT}\nspeaks = [\"{capability}@1\"]\nfronts = \"{id}\"\n\
                 provides = [\"{capability}\"]\n{adapter}"
            ),
        ),
    )
}

/// `one`'s plugin recorded in `ctx` as installed from `manifest`.
fn installed(ctx: &Ctx, one: Adapted, manifest: &str) {
    let Some(read) = declared(manifest) else {
        unreachable!("the manifest reads: {manifest}");
    };
    one.moved_in_as(ctx, read);
}

/// The request service these tests bring.
const OMBI: Adapted = Adapted {
    plugin: "ombi",
    adapter: "ombi-adapter",
    port: PORT,
};

/// A household watching on `server`, with Jellyfin and Emby installed, that asks through an
/// Ombi whose adapter declares `through`; and its settings file.
fn a_household(named: &str, server: &str, through: &str) -> (Ctx, std::path::PathBuf) {
    let at = lemonfiber_fixtures::scratch::Scratch::unmade(&format!("moving-{named}"));
    let env = at.join("config").join(".env");
    let _ = std::fs::create_dir_all(at.join("config"));
    let _ = std::fs::write(
        &env,
        format!("LEMONFIBER_FILLS=identity.source={server}-adapter,request.intake=ombi-adapter\n"),
    );
    let ctx = lemonfiber_testing::a_context()
        .settings(Settings {
            env_file: Some(env.clone()),
            stack_dir: Some(at.join("data").join("stack")),
            ..Settings::default()
        })
        .holding(at)
        .build();
    for (plugin, adapter, manifest) in [
        (
            "jellyfin",
            "jellyfin-adapter",
            manifest(
                "jellyfin",
                "identity.source",
                ["native = \"jellyfin\"", "", ""],
            ),
        ),
        (
            "emby",
            "emby-adapter",
            manifest("emby", "identity.source", ["native = \"emby\"", "", ""]),
        ),
        (
            "ombi",
            "ombi-adapter",
            manifest(
                "ombi",
                "request.intake",
                [
                    "",
                    through,
                    "[[ask]]\nservice = \"ombi\"\ncapability = \"identity.source\"\n",
                ],
            ),
        ),
    ] {
        let one = Adapted {
            plugin,
            adapter,
            port: PORT,
        };
        installed(&ctx, one, &manifest);
    }
    (ctx, env)
}

/// What `asked` prints in `ctx`.
async fn printed(ctx: &Ctx, asked: Linking) -> String {
    match dispatch(Command::Wiring(asked), ctx).await {
        Ok(outcome) => crate::render::shaped(&outcome).text(),
        Err(refused) => format!("{refused:?}"),
    }
}

/// The reading of choosing Emby.
fn choosing_emby() -> Linking {
    Linking::Fill(Filling {
        capability: "identity.source".to_owned(),
        service: "emby-adapter".to_owned(),
        reason: None,
        agreement: None,
    })
}

/// What the reading of choosing Emby prints to a household on Jellyfin that asks through an
/// Ombi whose adapter declares `through`, and what the settings hold as the choice after it.
async fn moving_to_emby(named: &str, through: &str) -> (String, Option<String>) {
    let (ctx, env) = a_household(named, "jellyfin", through);

    let said = printed(&ctx, choosing_emby()).await;

    let chosen = lemonfiber_core::config::store::read(&env)
        .ok()
        .and_then(|held| held.get("LEMONFIBER_FILLS").map(str::to_owned));
    (said, chosen)
}

/// **A household that could ask for nothing after the move is told so before it is made**,
/// from what its request service's own manifest declares, and nothing of the choice is
/// written.
#[tokio::test]
async fn moving_to_a_media_server_the_request_service_does_not_declare_says_nobody_could_ask() {
    let (said, chosen) = moving_to_emby("declared", "signs_in_through = [\"jellyfin\"]").await;

    assert!(
        said.contains("Nobody in the household could ask for anything after this."),
        "{said}"
    );
    assert!(!said.contains("not known"), "{said}");
    assert_eq!(
        chosen.as_deref(),
        Some("identity.source=jellyfin-adapter,request.intake=ombi-adapter")
    );
}

/// The same request service declaring nothing is said not to be known, and no more than that.
#[tokio::test]
async fn moving_away_from_what_a_request_service_does_not_declare_is_said_not_to_be_known() {
    let (said, _) = moving_to_emby("undeclared", "").await;

    assert!(
        said.contains("It is not known whether the household can sign in to ombi"),
        "{said}"
    );
    assert!(!said.contains("Nobody in the household"), "{said}");
}

/// The listing says it of a choice already made, before it lists anything.
#[tokio::test]
async fn a_household_that_can_ask_for_nothing_is_told_so_by_the_listing() {
    let (ctx, _) = a_household("listed", "emby", "signs_in_through = [\"jellyfin\"]");

    let said = printed(&ctx, Linking::Read).await;

    assert!(
        said.contains("Nobody in the household can ask for anything now."),
        "{said}"
    );
}

/// A household running none of the forms its request service is in loses nothing by the choice.
#[tokio::test]
async fn a_request_service_the_household_does_not_run_is_not_spoken_of() {
    let (mut ctx, _) = a_household("unused", "jellyfin", "signs_in_through = [\"jellyfin\"]");
    ctx.seams.engine = Arc::new(Reporting::holding(
        &["caddy"],
        Lifecycle::Running,
        Health::Healthy,
    ));

    let said = printed(&ctx, choosing_emby()).await;

    assert!(!said.contains("Nobody in the household"), "{said}");
    assert!(!said.contains("not known"), "{said}");
}

/// What each member leaves behind is asked of the request service and said before the choice
/// is made.
#[tokio::test]
async fn moving_says_how_many_requests_each_member_leaves_behind() {
    let (ctx, _) = a_household(
        "left",
        "jellyfin",
        "signs_in_through = [\"jellyfin\", \"emby\"]",
    );
    let decided = |id| HouseholdRequest {
        id,
        made: None,
        member: "ana".to_owned(),
        member_id: Some("7".to_owned()),
        kind: None,
        title_id: None,
        item: None,
        arrived: None,
        shelf_id: None,
        request_status: Some(RequestStatus::Approved),
        media_status: None,
    };
    let mut ctx = ctx.with_http(Fake::by_path(vec![(
        path_of("request.intake", 1, "requests"),
        answered(&[decided(1), decided(2)]),
    )]));
    ctx.seams.engine = Arc::new(OMBI.running());

    let said = printed(&ctx, choosing_emby()).await;

    assert!(said.contains("ana — 2 requests"), "{said}");
    assert!(
        said.contains("would stay with the accounts the household leaves"),
        "{said}"
    );
}

/// Ombi's ask on a media server it does not sign a household in through, with `instead`.
fn parted(instead: Vec<Instead>) -> Unfilled {
    Unfilled {
        by: "ombi".to_owned(),
        capability: "identity.source".to_owned(),
        native: Some(Apis::one("jellyfin")),
        files: None,
        media_types: Vec::new(),
        instead: Some(instead),
    }
}

/// **That nobody can ask is the first thing said**, with the commands that cure it, and it is
/// not said again as an ask nothing fills.
#[test]
fn that_nobody_can_ask_comes_before_anything_else() {
    let way = Instead {
        capability: "request.intake".to_owned(),
        service: "seerr-adapter".to_owned(),
    };
    let said = substituted(&substituting(false, vec![parted(vec![way])])).text();

    assert!(
        said.trim_start()
            .starts_with("Nobody in the household could ask for anything after this."),
        "{said}"
    );
    assert!(
        said.contains("ombi signs them in through jellyfin, and the media server chosen"),
        "{said}"
    );
    assert!(
        said.contains("lemonfiber wiring fill request.intake seerr-adapter"),
        "{said}"
    );
    assert!(!said.contains("nothing filling"), "{said}");

    let made = substituted(&substituting(true, vec![parted(Vec::new())])).text();
    assert!(
        made.contains("Nobody in the household can ask for anything now."),
        "{made}"
    );
    assert!(made.contains("that fits is installed"), "{made}");
}

#[test]
fn a_request_service_that_does_not_say_is_said_not_to() {
    let mut report = substituting(false, Vec::new());
    report.sign_in_unknown = Some("Ombi".to_owned());

    let said = substituted(&report).text();

    assert!(
        said.contains("It is not known whether the household can sign in to Ombi"),
        "{said}"
    );
}

/// Each member is named with how many stay behind; not known and nobody are told apart.
#[test]
fn what_stays_behind_is_said_member_by_member() {
    let leaving = |members| {
        let mut report = substituting(false, Vec::new());
        report.requests_left = Some(RequestsLeft { members });
        substituted(&report).text()
    };
    let one = |member: &str, requests| MemberRequests {
        member: member.to_owned(),
        requests,
    };

    let said = leaving(Some(vec![one("ana", 3), one("ben", 1)]));
    assert!(said.contains("ana — 3 requests"), "{said}");
    assert!(said.contains("ben — 1 request\n"), "{said}");
    assert!(leaving(None).contains("is not known"));
    assert!(!leaving(Some(Vec::new())).contains("requests"));

    let mut made = substituting(true, Vec::new());
    made.requests_left = Some(RequestsLeft {
        members: Some(vec![one("ana", 3)]),
    });
    let said = substituted(&made).text();
    assert!(
        said.contains("stay with the accounts the household left"),
        "{said}"
    );
}
