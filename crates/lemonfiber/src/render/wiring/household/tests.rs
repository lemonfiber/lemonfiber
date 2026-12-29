use lemonfiber_core::app::{dispatch, Command, Ctx, Filling, Linking};
use lemonfiber_core::config::Settings;
use lemonfiber_core::model::{MemberRequests, RequestsLeft};
use lemonfiber_core::wiring::{Apis, Instead, Unfilled};
use lemonfiber_testing::adapted::{declared, Adapted, PORT};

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

/// What the reading of choosing Emby prints to a household on Jellyfin that asks through an
/// Ombi whose adapter declares `through`, and what the settings hold as the choice after it.
async fn moving_to_emby(named: &str, through: &str) -> (String, Option<String>) {
    let at = lemonfiber_fixtures::scratch::Scratch::unmade(&format!("moving-{named}"));
    let env = at.join("config").join(".env");
    let _ = std::fs::create_dir_all(at.join("config"));
    let _ = std::fs::write(
        &env,
        "LEMONFIBER_FILLS=identity.source=jellyfin-adapter,request.intake=ombi-adapter\n",
    );
    let ctx = lemonfiber_testing::a_context()
        .settings(Settings {
            env_file: Some(env.clone()),
            stack_dir: Some(at.join("data").join("stack")),
            ..Settings::default()
        })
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

    let read = dispatch(
        Command::Wiring(Linking::Fill(Filling {
            capability: "identity.source".to_owned(),
            service: "emby-adapter".to_owned(),
            reason: None,
            agreement: None,
        })),
        &ctx,
    )
    .await;

    let said = match read {
        Ok(outcome) => crate::render::shaped(&outcome).text(),
        Err(refused) => format!("{refused:?}"),
    };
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
}
