//! The port drawn, kept and drawn again, and what the engine says of where this machine is
//! reached.

use std::net::Ipv4Addr;

use super::super::holding::{looked, Look, Standing};
use super::super::record::{self, Holder};
use super::super::tests::{desktop, ended, given, keep, kept, machine, unasked, Ports, GATEWAY};
use super::{at_random, prepared, Drawing, FIRST, LAST};
use crate::app::Ctx;
use crate::platform::Environment;
use crate::ports::random::Random;
use lemonfiber_fixtures::support::FixedRandom;

/// Every port drawn is in the range, however the randomness falls.
#[test]
fn a_port_is_drawn_from_its_range_alone() {
    for bytes in [[0, 0], [0x31, 0xdf], [0x31, 0xe0], [0x80, 0], [0xf9, 0x5f]] {
        let drawn = at_random(&FixedRandom(Some(bytes.to_vec())));
        assert!(
            drawn.is_some_and(|port| (FIRST..=LAST).contains(&port)),
            "{bytes:?}: {drawn:?}"
        );
    }
    assert_eq!(at_random(&FixedRandom(Some(vec![0, 0]))), Some(FIRST));
    assert_eq!(at_random(&FixedRandom(Some(vec![0x31, 0xdf]))), Some(LAST));
    assert_eq!(at_random(&FixedRandom(None)), None);
    assert_eq!(
        at_random(&FixedRandom(Some(vec![0xff, 0xff]))),
        None,
        "a draw that would favour the first ports is drawn again"
    );
}

#[tokio::test]
async fn a_port_is_drawn_once_and_kept_from_run_to_run() {
    let (ctx, _ports) = desktop("drawn-once");

    assert_eq!(prepared(&ctx, Drawing::Afresh).await, Ok(true));
    let first = kept(&ctx);
    assert!(first
        .port
        .is_some_and(|port| (FIRST..=LAST).contains(&port)));
    assert_eq!(first.gateway, Some(GATEWAY));
    assert!(first.wanted);

    assert_eq!(prepared(&ctx, Drawing::Afresh).await, Ok(false));
    assert_eq!(prepared(&ctx, Drawing::First).await, Ok(false));
    assert_eq!(kept(&ctx).port, first.port);
}

/// Another program on the port has a seed or an `up` draw another, and a run that only
/// serves draws none.
#[tokio::test(start_paused = true)]
async fn another_is_drawn_only_by_an_act_and_only_where_another_program_holds_it() {
    let (ctx, ports) = desktop("drawn-again");
    assert_eq!(prepared(&ctx, Drawing::Afresh).await, Ok(true));
    let first = kept(&ctx).port.unwrap_or_default();
    ports.taken_by_another(first);

    assert_eq!(prepared(&ctx, Drawing::First).await, Ok(false));
    assert_eq!(kept(&ctx).port, Some(first));

    assert_eq!(prepared(&ctx, Drawing::Afresh).await, Ok(true));
    assert_ne!(kept(&ctx).port, Some(first));
}

/// A run of lemonfiber serving on the port is never what has another drawn, nor is a program
/// that lets go of it while it is looked at.
#[tokio::test(start_paused = true)]
async fn a_port_lemonfiber_holds_or_that_is_let_go_of_is_kept() {
    let (ctx, ports) = desktop("drawn-ours");
    assert_eq!(prepared(&ctx, Drawing::Afresh).await, Ok(true));
    let port = kept(&ctx).port.unwrap_or_default();

    let mut serving = Standing::default();
    let look = looked(&ctx, Holder::Metrics, &mut serving, true).await;
    assert_eq!(look, Look::Here((Ipv4Addr::LOCALHOST, port).into()));
    assert_eq!(prepared(&ctx, Drawing::Afresh).await, Ok(false));

    keep(&ctx, &mut |kept| kept.served = None);
    assert_eq!(
        prepared(&ctx, Drawing::Afresh).await,
        Ok(false),
        "what answers there presents this machine's certificate"
    );
    drop(serving);

    ports.taken_by_another(port);
    let letting_go = async {
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        ports.let_go(port);
    };
    let (settled, ()) = tokio::join!(prepared(&ctx, Drawing::Afresh), letting_go);
    assert_eq!(settled, Ok(false));
    assert_eq!(kept(&ctx).port, Some(port));
}

#[tokio::test]
async fn no_port_is_kept_where_none_is_free_or_none_can_be_drawn() {
    let (ctx, ports) = desktop("drawn-none");
    ports.filled();
    assert!(prepared(&ctx, Drawing::Afresh)
        .await
        .is_err_and(|why| why.contains("32767")));
    assert_eq!(kept(&ctx).port, None);

    let (ctx, _ports) = desktop("drawn-unrandom");
    let ctx = ctx.with_random(std::sync::Arc::new(FixedRandom(None)));
    assert!(prepared(&ctx, Drawing::Afresh)
        .await
        .is_err_and(|why| why.contains("randomness")));
}

/// Where the engine gives this machine no address, nothing can be listened on, and an engine
/// that was not asked takes back nothing it said before.
#[tokio::test]
async fn an_engine_that_was_not_asked_takes_back_nothing_it_said() {
    let ports = Ports::default();
    let native = machine("engine-given", Environment::LinuxNative, given(), &ports);
    assert_eq!(prepared(&native, Drawing::Afresh).await, Ok(true));
    let before = kept(&native);

    let silent = native
        .clone()
        .with_program(lemonfiber_fixtures::proving::Proving::answering(unasked()));
    assert_eq!(prepared(&silent, Drawing::Afresh).await, Ok(false));
    assert_eq!(kept(&native).gateway, before.gateway);

    let two = native
        .clone()
        .with_program(lemonfiber_fixtures::proving::Proving::answering(ended(1)));
    assert_eq!(prepared(&two, Drawing::Afresh).await, Ok(true));
    assert_eq!(kept(&native).gateway, None);
    assert_eq!(kept(&native).ungiven.as_deref(), Some("it is given two"));

    let never = machine("engine-silent", Environment::LinuxNative, unasked(), &ports);
    assert!(prepared(&never, Drawing::Afresh).await.is_err());
}

#[tokio::test]
async fn an_address_that_is_not_this_machines_is_drawn_no_port_on() {
    let ports = Ports::default();
    ports.astray(true);
    let ctx = machine("drawn-astray", Environment::LinuxNative, given(), &ports);
    assert!(prepared(&ctx, Drawing::Afresh)
        .await
        .is_err_and(|why| why.contains("not an address of this machine")));
}

#[tokio::test]
async fn an_engine_on_another_machine_is_not_asked_and_has_no_port_drawn() {
    let (mut ctx, ports) = desktop("drawn-remote");
    ctx.settings.docker = crate::ports::docker::Target::at(
        "ssh://operator@server",
        crate::ports::docker::Origin::Variable,
    );
    assert!(prepared(&ctx, Drawing::Afresh)
        .await
        .is_err_and(|why| why.contains("another machine")));
    assert_eq!((kept(&ctx).port, kept(&ctx).gateway), (None, None));
    assert_eq!(ports.ever(), (0, 0));
}

/// Randomness another run keeps a port of its own beneath, as it is drawn from.
struct Meanwhile(Ctx, u16);

impl Random for Meanwhile {
    fn bytes(&self, _n: usize) -> Option<Vec<u8>> {
        assert_eq!(
            record::changed(&self.0, &mut |kept| kept.port = Some(self.1)),
            Ok(())
        );
        Some(vec![0, 0])
    }
}

/// Two runs that draw at once settle on one port: the one kept first.
#[tokio::test]
async fn a_port_another_run_kept_while_this_one_drew_is_kept() {
    let (ctx, _ports) = desktop("drawn-at-once");
    let drawing = ctx
        .clone()
        .with_random(std::sync::Arc::new(Meanwhile(ctx.clone(), 30_000)));
    assert_eq!(prepared(&drawing, Drawing::Afresh).await, Ok(true));
    assert_eq!(kept(&ctx).port, Some(30_000));
}

/// The port another program holds is not drawn again, and with no certificate to know this
/// machine's own listener by, what holds it is another program.
#[tokio::test(start_paused = true)]
async fn the_port_another_program_holds_is_never_the_one_drawn_again() {
    let (mut ctx, ports) = desktop("drawn-same");
    ctx.settings.companion = None;
    let always = std::sync::Arc::new(FixedRandom(Some(vec![0, 0])));
    let fixed = ctx.clone().with_random(always);
    assert_eq!(prepared(&fixed, Drawing::Afresh).await, Ok(true));
    assert_eq!(kept(&ctx).port, Some(FIRST));
    ports.taken_by_another(FIRST);

    assert!(prepared(&fixed, Drawing::Afresh)
        .await
        .is_err_and(|why| why.contains("32767")));
    assert_eq!(kept(&ctx).port, Some(FIRST));
}
