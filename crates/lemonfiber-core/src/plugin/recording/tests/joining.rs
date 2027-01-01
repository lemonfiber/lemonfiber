use std::path::Path;
use std::sync::Arc;

use lemonfiber_fixtures::ports::Chance;
use lemonfiber_fixtures::proving::Proving;
use lemonfiber_fixtures::serving::Serves;

use super::super::{Failed, Recorded, Recorder, Took, record};
use super::asking::{SERVED, answering, noted, sonarr, source, took};
use crate::ports::http::Http;
use crate::ports::program::Unran;
use crate::ports::serving::Standing;

const GUARDED: &str = "recordings/sonarr/library-curate-guarded.json";
const WANTED: &str = "recordings/sonarr/library-curate-wanted.json";

const SIBLINGS: &str = r#"
[[service]]
id          = "sonarr-redis"
name        = "Redis"
image       = "docker.io/library/redis"
digest      = "sha256:1111111111111111111111111111111111111111111111111111111111111111"
tag         = "7.4.1"
criticality = "core"
memory_mib  = 64
args        = ["redis-server", "/config/redis.conf"]

[[service]]
id          = "sonarr-postgres"
name        = "PostgreSQL"
image       = "docker.io/library/postgres"
digest      = "sha256:2222222222222222222222222222222222222222222222222222222222222222"
tag         = "16.6"
criticality = "core"
memory_mib  = 256

[service.env]
POSTGRES_PASSWORD = { secret = "database-password" }

[[secret]]
id     = "redis-password"
of     = "sonarr-redis"
minted = true
why    = "Lets Sonarr reach its Redis"

[[secret]]
id     = "database-password"
of     = "sonarr-postgres"
minted = true
why    = "Lets Sonarr reach its database"
"#;

fn joining() -> String {
    let joined = SERVED.replacen(
        "replaces    = \"sonarr\"\n",
        "replaces    = \"sonarr\"\njoins       = [\"sonarr-redis\", \"sonarr-postgres\"]\n\n[service.env]\nREDIS_PASSWORD    = { secret = \"redis-password\" }\nDATABASE_PASSWORD = { secret = \"database-password\" }\n",
        1,
    );
    joined
        .replace("[[proof]]\n", "[[proof]]\nservice = \"sonarr\"\n")
        .replacen("\n[[proof]]", &format!("{SIBLINGS}\n[[proof]]"), 1)
}

fn seeded(at: &Path) {
    let config = at.join("config/sonarr-redis");
    let _ = std::fs::create_dir_all(&config);
    let _ = std::fs::write(
        config.join("redis.conf"),
        "requirepass {{secret:redis-password}}\n",
    );
    noted(at, GUARDED, "Refused without the key.");
    noted(at, WANTED, "Read as nobody.");
}

async fn recorded(at: &Path, serving: &Serves) -> Option<Recorded> {
    let program = Proving::fencing();
    let http = answering("{\"records\": []}");
    let shared = || -> Arc<dyn Http> { Arc::clone(&http) as Arc<dyn Http> };
    record(
        at,
        Recorder {
            program: program.as_ref(),
            serving,
            transport: &shared,
            random: &Chance::turning(1),
            taking: &crate::plugin::Retaking::default(),
            confined: &lemonfiber_adapters::Disk,
            patience: std::time::Duration::from_secs(2),
            fence: Some(crate::plugin::recording::tests::FENCE_IMAGE),
            fetching: None,
        },
    )
    .await
    .ok()
}

fn variable(env: &[String], name: &str) -> String {
    env.iter()
        .find_map(|one| one.strip_prefix(&format!("{name}=")))
        .unwrap_or_default()
        .to_owned()
}

#[tokio::test]
async fn each_joined_sibling_is_started_first_and_every_container_holds_one_value_per_secret() {
    let at = source("joining-one-value", &joining());
    seeded(&at);
    let serving = sonarr();
    let read = recorded(&at, &serving).await;
    assert!(
        read.as_ref()
            .is_some_and(|read| read.refusals.is_empty() && read.failed.is_empty()),
        "{read:?}"
    );
    assert_eq!(took(read.as_ref()), vec![Took::Written, Took::Written]);

    let asked = serving.asked();
    let aliases: Vec<&str> = asked.iter().map(|serve| serve.alias.as_str()).collect();
    assert_eq!(aliases, ["sonarr-redis", "sonarr-postgres", "sonarr"]);
    let fences = serving.fences();
    assert_eq!(
        fences
            .iter()
            .map(|one| one.alias.as_str())
            .collect::<Vec<_>>(),
        aliases,
        "each container runs inside a fence of its own"
    );
    assert!(fences.iter().all(|fence| {
        fence
            .env
            .contains(&"LEMONFIBER_FENCE_NAMES=sonarr-redis,sonarr-postgres,sonarr".to_owned())
    }));
    assert_eq!(serving.unfenced().len(), 3);
    let (Some(postgres), Some(sonarr)) = (asked.get(1), asked.get(2)) else {
        return;
    };
    let conf = serving
        .mounted()
        .into_iter()
        .find(|(path, _)| path.ends_with("/redis.conf"))
        .map(|(_, bytes)| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default();
    let redis = variable(&sonarr.env, "REDIS_PASSWORD");
    assert!(!redis.is_empty());
    assert_eq!(conf, format!("requirepass {redis}\n"));
    let database = variable(&sonarr.env, "DATABASE_PASSWORD");
    assert!(!database.is_empty());
    assert_ne!(database, redis);
    assert_eq!(variable(&postgres.env, "POSTGRES_PASSWORD"), database);
    assert_eq!(serving.removed().len(), 3);
}

#[tokio::test]
async fn a_sibling_that_cannot_start_fails_its_service_before_it_starts() {
    let at = source("joining-unstarted", &joining());
    seeded(&at);
    let serving = Serves::refusing(Unran::Unreachable {
        reason: "no engine in a test".to_owned(),
    });
    let read = recorded(&at, &serving).await;
    let failed = read.map(|read| read.failed).unwrap_or_default();
    assert_eq!(
        failed
            .iter()
            .map(|one| (one.service.as_str(), one.step.as_str()))
            .collect::<Vec<_>>(),
        [("sonarr", "joined sibling")]
    );
    assert_eq!(serving.asked().len(), 1);
    assert!(serving.removed().is_empty());
}

#[tokio::test]
async fn a_sibling_that_exits_before_its_health_passes_fails_its_service_with_its_log() {
    let at = source("joining-exited", &joining());
    seeded(&at);
    let serving = sonarr()
        .standing(Standing::Exited(1))
        .logging("redis refused 4f1c2d3e5a6b7c8d9e0f\n");
    let read = recorded(&at, &serving).await;
    assert_eq!(
        read.map(|read| read.failed).unwrap_or_default(),
        vec![Failed {
            service: "sonarr".to_owned(),
            step: "joined sibling".to_owned(),
            why: "sonarr-redis: it exited 1 before its health passed".to_owned(),
            log: vec!["redis refused <redacted>".to_owned()],
            asked: Vec::new(),
        }]
    );
    assert_eq!(serving.asked().len(), 1);
    assert_eq!(serving.removed().len(), 1);
}

/// The joining manifest, its Redis started over `recording/redis.conf` in its recordings.
fn replacing() -> String {
    joining().replace(
        "args        = [\"redis-server\", \"/config/redis.conf\"]\n",
        "args        = [\"redis-server\", \"/config/redis.conf\"]\n\
         recorded_replacements = { \"redis.conf\" = \"recording/redis.conf\" }\n",
    )
}

#[tokio::test]
async fn a_sibling_whose_starting_files_will_not_be_copied_fails_its_service_before_any_starts() {
    let at = source("joining-uncopied", &replacing());
    seeded(&at);
    let serving = sonarr();
    let read = recorded(&at, &serving).await;
    let failed = read.map(|read| read.failed).unwrap_or_default();
    assert!(
        matches!(failed.as_slice(), [Failed { service, step, why, .. }]
            if service == "sonarr" && step == "joined sibling"
                && why.contains("recording/redis.conf is not there")),
        "{failed:?}"
    );
    assert!(serving.asked().is_empty());
}

#[tokio::test]
async fn a_joined_sibling_is_started_over_the_file_that_replaces_its_starting_file() {
    let at = source("joining-replaced", &replacing());
    seeded(&at);
    let _ = std::fs::create_dir_all(at.join("recording"));
    let _ = std::fs::write(
        at.join("recording/redis.conf"),
        "save \"\"\nrequirepass {{secret:redis-password}}\n",
    );
    let serving = sonarr();

    let read = recorded(&at, &serving).await;

    assert!(
        read.as_ref()
            .is_some_and(|read| read.refusals.is_empty() && read.failed.is_empty()),
        "{read:?}"
    );
    let password = serving
        .asked()
        .last()
        .map(|asking| variable(&asking.env, "REDIS_PASSWORD"))
        .unwrap_or_default();
    assert!(!password.is_empty());
    let laid: Vec<String> = serving
        .mounted()
        .into_iter()
        .filter(|(path, _)| path.ends_with("/redis.conf"))
        .map(|(_, bytes)| String::from_utf8_lossy(&bytes).into_owned())
        .collect();
    assert_eq!(laid, vec![format!("save \"\"\nrequirepass {password}\n")]);
}
