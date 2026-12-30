use lemonfiber_fixtures::ports::Renamed;

use super::super::{endpoint_host, known, NOWHERE};
use super::{answering, asking, delivered, said, unread};
use crate::config::storage::Export;
use crate::ports::docker::{Origin, Target};

#[tokio::test]
async fn where_the_household_reaches_this_machine_is_replaced_and_its_own_loopback_is_not() {
    let (ctx, _) = asking("addresses", answering());
    let mut ctx = ctx.with_site(Renamed::called(Some("kelder-nas.local")));
    ctx.settings.household_host = Some("192.168.7.20".to_owned());
    ctx.settings.household_domain = Some("kuil.example".to_owned());
    ctx.settings.events_address = Some("https://meldingen.example:8443".to_owned());
    let _ = ctx
        .settings
        .env_file
        .as_deref()
        .map(|env| std::fs::write(env, "LAN_BIND=10.1.2.3\n"));

    let known = known(&ctx).await;

    for address in [
        "192.168.7.20",
        "kuil.example",
        "meldingen.example",
        "kelder-nas.local",
        "kelder-nas",
        "10.1.2.3",
    ] {
        assert_eq!(said(&known, address), "<address-1>", "{address}");
    }
}

#[tokio::test]
async fn an_address_every_machine_has_is_no_name_of_this_one() {
    let (ctx, _) = asking("loopback", answering());
    let mut ctx = ctx.with_site(Renamed::called(Some("localhost")));
    ctx.settings.household_host = Some("127.0.0.1".to_owned());
    let _ = ctx
        .settings
        .env_file
        .as_deref()
        .map(|env| std::fs::write(env, "LAN_BIND=0.0.0.0\n"));

    let known = known(&ctx).await;

    let line = "bound to 0.0.0.0, reached at http://127.0.0.1:80 and http://localhost:80";
    assert_eq!(said(&known, line), line);
}

#[tokio::test]
async fn settings_that_cannot_be_read_leave_the_addresses_in_them_unread() {
    let (mut ctx, _) = asking("unset", answering());
    let _ = ctx.settings.env_file.as_deref().map(|env| {
        let _ = std::fs::remove_file(env);
        std::fs::create_dir_all(env)
    });
    assert!(unread(&known(&ctx).await).join("\n").contains("addresses"));

    ctx.settings.env_file = None;
    let unread = unread(&known(&ctx).await);
    let mut addresses = unread.iter().filter(|gap| gap.contains("addresses"));
    assert!(
        addresses.all(|gap| gap.starts_with(NOWHERE)),
        "settings that are not there were said to be unread: {unread:?}"
    );
}

#[tokio::test]
async fn the_machine_the_data_is_kept_on_is_replaced_however_it_is_named() {
    let (mut ctx, _) = asking("kept-on", answering());
    ctx.settings.nfs = Some(Export {
        server: "schijven.kuil.example".to_owned(),
        path: "/volume1".to_owned(),
    });
    for (named, host) in [
        ("NAS_HOST=opslag-boven\n", "opslag-boven"),
        (
            "DATA_ROOT=nfs://zolder.kuil.example/media\n",
            "zolder.kuil.example",
        ),
        ("DATA_ROOT=nfs://[fe80::7]/media\n", "fe80::7"),
        ("", "schijven.kuil.example"),
    ] {
        let env = ctx.settings.env_file.as_deref();
        let _ = env.map(|env| std::fs::write(env, named));

        let known = known(&ctx).await;

        assert_eq!(
            said(&known, &format!("{host} did not answer")),
            "<address-1> did not answer",
            "{named}"
        );
    }
}

#[tokio::test]
async fn the_machine_whose_engine_is_used_and_its_context_are_replaced_where_it_is_another() {
    let (mut ctx, _) = asking("engine", answering());
    let context = || Origin::Context("annas-huis".to_owned());
    for (target, sentence) in [
        (
            Target::at("ssh://media@nas.annas-huis.nl", Origin::Variable),
            "nas.annas-huis.nl did not accept the SSH login",
        ),
        (
            Target::at("nas.annas-huis.nl:2375", Origin::Variable),
            "nas.annas-huis.nl did not accept the SSH login",
        ),
        (
            Target::at("tcp://10.9.8.7:2375", context()),
            "10.9.8.7 did not accept the SSH login",
        ),
        (
            Target::at("ssh://nas.annas-huis.nl", context()),
            "annas-huis did not accept the SSH login",
        ),
        (
            Target::missing("annas-huis"),
            "annas-huis did not accept the SSH login",
        ),
    ] {
        ctx.settings.docker = target;
        let known = known(&ctx).await;
        assert_eq!(
            said(&known, sentence),
            "<address-1> did not accept the SSH login",
            "{:?}",
            ctx.settings.docker
        );
    }

    let here = "desktop-linux reached over unix:///Users/joop/.docker/run/docker.sock";
    let socket = "unix:///Users/joop/.docker/run/docker.sock";
    ctx.settings.docker = Target::at(socket, Origin::Context("desktop-linux".to_owned()));
    assert_eq!(
        said(&known(&ctx).await, here),
        "desktop-linux reached over unix:///Users/<member-1>/.docker/run/docker.sock"
    );
}

#[test]
fn the_host_of_an_endpoint_is_read_however_it_is_written() {
    for (endpoint, host) in [
        ("ssh://media@nas:22", Some("nas")),
        ("tcp://[fe80::7]:2375", Some("fe80::7")),
        ("nas:2375/path", Some("nas")),
        ("https://", None),
    ] {
        assert_eq!(endpoint_host(endpoint).as_deref(), host, "{endpoint}");
    }
}

#[tokio::test]
async fn where_alerts_go_is_replaced_but_for_a_service_of_the_stack() {
    let (ctx, paths) = asking("alerted", answering());
    let _ = paths.as_ref().map(delivered);
    let alerted = |host: &str| {
        let _ = paths.as_ref().map(|paths| {
            crate::notify::backends::changed(&paths.notify_backends(), &mut |kept| {
                for one in &mut kept.backends {
                    one.url = format!("http://{host}:8080/x");
                }
                Ok(())
            })
        });
    };

    alerted("ntfy.kuil.example");
    let gone = known(&ctx).await;
    assert_eq!(
        said(&gone, "http://ntfy.kuil.example:8080/x timed out"),
        "http://<address-1>:8080/x timed out"
    );
    assert!(unread(&gone).is_empty(), "{:?}", unread(&gone));

    let service = known(&ctx).await.ours.first().cloned().unwrap_or_default();
    assert!(!service.is_empty(), "the stack has no service");
    alerted(&service);
    let line = format!("http://{service}:8080/x timed out");
    assert_eq!(said(&known(&ctx).await, &line), line);
}
