use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;

use lemonfiber_fixtures::proving::Proving;

use super::{asked_of, Answered, Reached, ASK};
use crate::app::Ctx;
use crate::ports::program::{Joined, Unran};
use crate::test_support::a_context;

const IMAGE: &str = "ghcr.io/lemonfiber/egress@sha256:9e1d";
const ADDRESS: &str = "http://192.168.1.20:8096/films";
const SHA256: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

fn machine(program: &Arc<Proving>) -> Ctx {
    let mut ctx = a_context().build();
    ctx.seams.program = Arc::clone(program) as Arc<dyn crate::ports::program::Program>;
    ctx
}

async fn finds(program: &Arc<Proving>, held: Option<&str>) -> Result<Answered, String> {
    asked_of(&machine(program), Some(IMAGE), ADDRESS, (held, "/about")).await
}

const TOLD: &str = r#"{"address":"192.168.1.20","certificate_sha256":null,"trusted":true,
    "status":200,"location":null,"body":"{}"}"#;

#[tokio::test]
async fn a_container_is_handed_the_address_and_nothing_secret_and_says_what_answered() {
    let program = Proving::exiting(0, TOLD);

    assert_eq!(
        finds(&program, None).await,
        Ok(Answered::Told {
            reached: Reached {
                address: IpAddr::V4(Ipv4Addr::new(192, 168, 1, 20)),
            },
            status: 200,
            location: None,
            body: "{}".to_owned(),
        })
    );
    let runs = program.asked();
    let run = runs.first();
    assert_eq!(
        run.map(|run| (run.args.clone(), run.env.clone())),
        Some((
            vec!["line".to_owned(), ASK.to_owned(), "/about".to_owned()],
            vec![format!("LINE_ADDRESS={ADDRESS}")]
        ))
    );
    assert_eq!(
        run.map(|run| run.network.clone()),
        Some(Joined::Outward("host.docker.internal".to_owned()))
    );
    assert_eq!(
        run.map(|run| (run.read_only, run.bound.is_none(), run.cap_add.is_empty())),
        Some((true, true, true))
    );
    assert_eq!(
        run.map(|run| run.cap_drop.clone()),
        Some(vec!["ALL".to_owned()])
    );
}

#[tokio::test]
async fn a_certificate_agreed_to_is_handed_over_and_one_nobody_agreed_to_is_said() {
    let program = Proving::exiting(
        0,
        &format!(
            r#"{{"address":"192.168.1.20","certificate_sha256":"{SHA256}","trusted":false,
            "status":null,"location":null,"body":null}}"#
        ),
    );

    assert_eq!(
        finds(&program, Some(SHA256)).await,
        Ok(Answered::Untrusted {
            sha256: SHA256.to_owned()
        })
    );
    assert_eq!(
        program.asked().first().map(|run| run.env.clone()),
        Some(vec![
            format!("LINE_ADDRESS={ADDRESS}"),
            format!("LINE_CERTIFICATE_SHA256={SHA256}")
        ])
    );
}

#[tokio::test]
async fn why_nothing_answered_is_said_in_the_programs_words() {
    let refused = finds(&Proving::exiting(1, "connection refused\n"), None).await;
    assert_eq!(refused, Err("connection refused".to_owned()));
}

#[tokio::test]
async fn an_answer_that_cannot_be_read_is_never_taken_for_one() {
    for said in [
        String::new(),
        "{}".to_owned(),
        TOLD.replace("200", "null"),
        TOLD.replace("true", "false"),
        TOLD.replace(
            r#""certificate_sha256":null,"trusted":true"#,
            r#""certificate_sha256":"not a digest","trusted":false"#,
        ),
        TOLD.replace(r#""body""#, r#""more":1,"body""#),
    ] {
        let read = finds(&Proving::exiting(0, &said), None).await;
        assert!(
            matches!(&read, Err(why) if why.contains("cannot be read")),
            "{said:?}: {read:?}"
        );
    }
    assert!(finds(&Proving::exiting(125, TOLD), None).await.is_err());
    assert!(finds(&Proving::overrunning(TOLD), None).await.is_err());
    assert!(finds(&Proving::unreachable(), None).await.is_err());
    let unpinned = asked_of(
        &machine(&Proving::exiting(0, TOLD)),
        None,
        ADDRESS,
        (None, "/about"),
    )
    .await;
    assert!(unpinned.is_err_and(|why| why.contains("pins no image")));
}

#[tokio::test]
async fn an_engine_that_will_not_set_what_the_line_needs_is_told_apart_by_the_setting() {
    let refused = |reason: &str| {
        Proving::answering(Err(Unran::Refused {
            reason: reason.to_owned(),
        }))
    };
    let program = refused(
        "error during container init: open sysctl net.ipv4.tcp_wmem file: no such file or directory",
    );
    assert_eq!(
        finds(&program, None).await,
        Ok(Answered::Unset {
            setting: "net.ipv4.tcp_wmem".to_owned(),
        })
    );
    let asked = program.asked();
    let set = asked.first().map(|run| run.sysctls.len());
    assert_eq!(set, Some(crate::line::KERNEL.len()));

    assert!(finds(&refused("no space left on device"), None)
        .await
        .is_err());
}
