//! A quality sync speaking `quality.sync`, and the keys lemonfiber minted for the curators
//! it holds.

use crate::app::Ctx;

/// The quality sync the machine trusts as first-party.
const TRUSTED: &str = "recyclarr";

/// The stack's own quality sync, which the trusted one moves into its place.
const STACKS: &str = "recyclarr";

/// [`the_sync`], speaking its contract, under the name of the quality sync the machine
/// trusts as first-party, moving the stack's own quality sync into its place.
pub(crate) fn a_trusted_sync() -> crate::plugin::Installed {
    let mut sync = the_sync(true);
    let mut moved = crate::test_support::a_placed(STACKS, &[], None);
    moved.replaces = Some(STACKS.to_owned());
    sync.services.push(moved);
    if let Some(trusted) = crate::plugin::first_party::EMBEDDED
        .iter()
        .find(|one| one.plugin == TRUSTED)
    {
        trusted.plugin.clone_into(&mut sync.plugin);
        trusted.manifest.clone_into(&mut sync.manifest);
        trusted.tree.clone_into(&mut sync.tree);
    }
    sync
}

/// A plugin `syncer` whose service `sync` speaks `quality.sync` where `speaking` and
/// asks every curator.
pub(crate) fn the_sync(speaking: bool) -> crate::plugin::Installed {
    let mut installed = crate::test_support::contracted("syncer", "sync", "quality.sync");
    for placed in &mut installed.services {
        placed.asks = vec![crate::plugin::Asking {
            native: None,
            capability: "library.curate".to_owned(),
            each: true,
            files: None,
            media_types: Vec::new(),
        }];
        if !speaking {
            placed.speaks.clear();
        }
    }
    installed
}

/// `key` kept in `ctx`'s secret store as the key lemonfiber minted for every part the
/// bundle pins.
pub(crate) fn minted_for_every_part(ctx: &Ctx, key: &str) {
    let names: Vec<String> = lemonfiber_bundled::PINNED
        .iter()
        .filter_map(|pinned| lemonfiber_plugin::Manifest::from_toml(pinned.copy).ok())
        .flat_map(|manifest| {
            let installed = crate::plugin::Installed::of(&manifest);
            installed
                .declared
                .secrets
                .iter()
                .filter(|secret| secret.minted)
                .map(|secret| crate::settings::named(&installed.plugin, &secret.id))
                .collect::<Vec<_>>()
        })
        .collect();
    let keeping: Vec<crate::settings::Keeping<'_>> = names
        .iter()
        .map(|name| crate::settings::Keeping {
            name,
            value: key,
            from: crate::settings::Source::Minted,
            at: 1,
        })
        .collect();
    let at = crate::settings::secrets_at(ctx).unwrap_or_default();
    assert!(
        crate::settings::kept(
            &at,
            &keeping,
            &lemonfiber_fixtures::ports::Chance::cycling(),
            &|_| Ok(())
        )
        .is_ok()
    );
}

/// A machine whose register holds a sync speaking `quality.sync` beside the curators of
/// film and television, each keyed, rehearsing where `dry_run`, answering as `http` does.
pub(crate) fn machine(
    name: &str,
    http: std::sync::Arc<lemonfiber_fixtures::http::Fake>,
    dry_run: bool,
) -> Ctx {
    let scratch = lemonfiber_fixtures::scratch::Scratch::new(name);
    let project = scratch.path().to_path_buf();
    std::mem::forget(scratch);
    let mut ctx = crate::test_support::contracted_context(&project, "sync", true)
        .over(crate::test_support::embedded())
        .build()
        .with_http(http);
    ctx.settings.stack_dir = Some(project.clone());
    ctx.settings.env_file = Some(project.join(".env"));
    ctx.dry_run = dry_run;
    let directory = crate::app::project::directory(&ctx).unwrap_or_default();
    let key = crate::plugin::key_file(&directory, "sync");
    let _ = std::fs::create_dir_all(key.parent().unwrap_or(&key));
    let _ = std::fs::write(&key, crate::test_support::CONTRACTED_KEY);
    let mut register = crate::plugin::Register::empty();
    let _ = register.record(a_trusted_sync());
    for curator in crate::test_support::curators::ALL {
        if let Some(installed) = curator.installed() {
            let _ = register.record(installed);
        }
    }
    let _ = std::fs::write(
        project.join(crate::config::paths::PLUGINS),
        register.to_json().unwrap_or_default(),
    );
    minted_for_every_part(&ctx, "the-key");
    ctx
}

/// [`machine`], every curator moved in and its adapter, the sync and the media server
/// running.
pub(crate) fn running(name: &str, http: std::sync::Arc<lemonfiber_fixtures::http::Fake>) -> Ctx {
    let mut ctx = machine(name, http, false);
    for curator in crate::test_support::curators::ALL {
        curator.moved_in(&ctx);
    }
    ctx.seams.engine = std::sync::Arc::new(
        crate::test_support::contracted_engine(&["sync"])
            .alongside(crate::test_support::media::running())
            .alongside(crate::test_support::adapted::running(
                &crate::test_support::curators::ALL,
            )),
    );
    ctx
}

/// What the catalogue gives every curator's preset, the sync having last run at 100.
pub(crate) const CATALOGUE: &str = r#"{"catalogue":"read","intended":{"formats":["WEB Tier 01"],"profiles":[{"name":"WEB-1080p","minimum":0,"cutoff":10000,"scores":[{"format":"WEB Tier 01","score":1700}]}],"ran":100}}"#;

/// A curator holding the catalogue's one format, its profile scoring it `score`, and a
/// format of the operator's own.
pub(crate) fn curator(score: i32) -> String {
    format!(
        r#"{{"formats":[{{"id":1,"name":"WEB Tier 01"}},{{"id":2,"name":"Mine"}}],"profiles":[{{"id":4,"name":"WEB-1080p","minimum":0,"cutoff":10000,"scores":[{{"format":"WEB Tier 01","score":{score}}},{{"format":"Mine","score":-50}}]}}]}}"#
    )
}

/// `ctx` with every curator's adapter moved into its plugin and running beside the sync,
/// so a quality sync can read each curator back.
pub(crate) fn curating(ctx: &mut Ctx) {
    for curator in crate::test_support::curators::ALL {
        curator.moved_in(ctx);
    }
    ctx.seams.engine = std::sync::Arc::new(
        crate::test_support::contracted_engine(&["sync"])
            .alongside(crate::test_support::media::running())
            .alongside(crate::test_support::adapted::running(
                &crate::test_support::curators::ALL,
            )),
    );
}
