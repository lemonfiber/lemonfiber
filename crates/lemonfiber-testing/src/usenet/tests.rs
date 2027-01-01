use lemonfiber_core::config::Settings;
use lemonfiber_core::plugin::Register;
use lemonfiber_core::ports::service::Download;
use lemonfiber_fixtures::http::Answer;
use lemonfiber_fixtures::scratch::Scratch;

use super::super::context::a_context;
use lemonfiber_core::ports::filesystem::Beneath;
use lemonfiber_core::stack::Source;

use super::{
    ADAPTER, CARRIED, HELD_BY_THE_OPERATOR, PLUGIN, carrying, keyed, moved, moved_in, operation,
    reaching_beside_torrents, transfers, unkeyed, waiting,
};

#[test]
fn the_moved_plugin_is_sabnzbds_with_an_adapter_speaking_the_usenet_contract() {
    let installed = moved();

    assert_eq!(
        installed.as_ref().map(|one| one.plugin.as_str()),
        Some(PLUGIN)
    );
    assert!(
        installed.is_some_and(|one| one.services.iter().any(|placed| {
            placed.service == ADAPTER
                && placed
                    .speaks
                    .iter()
                    .any(|spoken| spoken == "download.usenet@1")
        }))
    );
}

#[test]
fn each_operation_is_asked_on_the_usenet_contracts_path() {
    assert_eq!(
        operation("transfers"),
        "/lemonfiber/download.usenet/v1/transfers"
    );
}

#[test]
fn an_unkeyed_client_is_recorded_with_no_key_written() {
    let directory = Scratch::new("usenet-unkeyed");
    let mut ctx = a_context()
        .settings(Settings {
            stack_dir: Some(directory.to_path_buf()),
            ..Settings::default()
        })
        .build();
    ctx.settings.env_file = Some(directory.join(".env"));

    unkeyed(&ctx);

    let kept = std::fs::read_to_string(directory.join(lemonfiber_core::config::paths::PLUGINS))
        .unwrap_or_default();
    let register = Register::parse(&kept).unwrap_or_else(|_| Register::empty());
    assert_eq!(
        register
            .installed()
            .iter()
            .map(|one| one.plugin.as_str())
            .collect::<Vec<_>>(),
        vec![PLUGIN]
    );
    assert!(!lemonfiber_core::plugin::key_file(&directory, ADAPTER).exists());
}

#[test]
fn what_is_coming_down_is_answered_on_the_transfers_path_as_the_contract_carries_it() {
    let (at, answer) = transfers(&[carrying()]);
    let carried: Option<Vec<Download>> = match answer {
        Answer::Reply(200, body) => serde_json::from_str(&body).ok(),
        _ => None,
    };

    assert_eq!(at, operation("transfers"));
    assert_eq!(
        carried.map(|downloads| {
            downloads
                .into_iter()
                .map(|one| one.name)
                .collect::<Vec<_>>()
        }),
        Some(vec![CARRIED.to_owned()])
    );
}

#[test]
fn a_client_moved_in_is_keyed_where_its_stack_is_and_one_keyed_holds_its_key_unwritten() {
    let over = |directory: &Scratch| Source::External(directory.leaked());
    let written = Scratch::new("usenet-moved-in");
    let mut ctx = a_context().over(over(&written)).build();
    ctx.settings.env_file = Some(written.join(".env"));
    moved_in(&ctx);

    let shared = Scratch::new("usenet-keyed");
    let mut beside = a_context().over(over(&shared)).build();
    beside.settings.env_file = Some(shared.join(".env"));
    let beside = keyed(beside);

    let at = |directory: &Scratch| lemonfiber_core::plugin::key_file(directory, ADAPTER);
    assert!(at(&written).exists());
    assert!(!at(&shared).exists());
    assert_eq!(
        beside.seams.confined.read(&at(&shared), &shared),
        Beneath::Read(super::super::adapted::KEY.to_owned())
    );
    assert!(
        shared
            .join(lemonfiber_core::config::paths::PLUGINS)
            .exists()
    );
}

#[test]
fn both_clients_reached_beside_each_other_are_recorded_and_keyed_where_the_stack_is() {
    let directory = Scratch::new("usenet-beside-torrents");
    let mut ctx = a_context()
        .over(Source::External(Box::leak(
            directory.to_path_buf().into_boxed_path(),
        )))
        .build();
    ctx.settings.env_file = Some(directory.join(".env"));

    let _ = reaching_beside_torrents(ctx);

    let kept = std::fs::read_to_string(directory.join(lemonfiber_core::config::paths::PLUGINS))
        .unwrap_or_default();
    let register = Register::parse(&kept).unwrap_or_else(|_| Register::empty());
    let mut recorded = register
        .installed()
        .iter()
        .map(|one| one.plugin.clone())
        .collect::<Vec<_>>();
    recorded.sort();
    assert_eq!(recorded, vec![super::super::torrent::PLUGIN, PLUGIN]);
    for adapter in [ADAPTER, super::super::torrent::ADAPTER] {
        assert!(lemonfiber_core::plugin::key_file(&directory, adapter).exists());
    }
}

#[test]
fn a_waiting_client_is_recorded_once_in_its_place_needing_what_only_the_operator_holds() {
    let directory = Scratch::new("usenet-waiting");
    let mut ctx = a_context()
        .over(Source::External(directory.leaked()))
        .build();
    ctx.settings.env_file = Some(directory.join(".env"));
    moved_in(&ctx);

    waiting(&ctx);

    let kept = std::fs::read_to_string(directory.join(lemonfiber_core::config::paths::PLUGINS))
        .unwrap_or_default();
    let register = Register::parse(&kept).unwrap_or_else(|_| Register::empty());
    let recorded = register.installed();
    assert_eq!(
        recorded
            .iter()
            .map(|one| one.plugin.as_str())
            .collect::<Vec<_>>(),
        vec![PLUGIN]
    );
    assert!(recorded.iter().all(|one| {
        one.declared
            .secrets
            .iter()
            .any(|secret| secret.id == HELD_BY_THE_OPERATOR)
            && one.services.iter().any(|placed| {
                placed.service == ADAPTER && placed.upstream.contains_key(HELD_BY_THE_OPERATOR)
            })
    }));
    assert!(lemonfiber_core::plugin::key_file(&directory, ADAPTER).exists());
}
