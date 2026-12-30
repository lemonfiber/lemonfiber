//! A stack service moved into its first-party plugin, asked through the adapter in front
//! of it.
//!
//! The plugin as the bundle pins it, recorded where a context keeps its plugins, and its
//! adapter keyed where its configuration is written and published on the host's loopback,
//! answering its contracts over whatever transport the test scripts. Each moved service a
//! test reaches names its plugin and adapter once, as an [`Adapted`], and asks the rest of
//! it here.

use std::sync::Arc;

use lemonfiber_contract::capabilities::owner::claim;
use lemonfiber_contract::wire;
use lemonfiber_core::app::Ctx;
use lemonfiber_core::plugin::{Installed, Register};
use lemonfiber_core::ports::docker::{Health, Lifecycle};
use lemonfiber_core::ports::filesystem::Confined;
use lemonfiber_core::ports::http::{Request, Response};
use lemonfiber_core::ports::service::Owner;
use lemonfiber_core::stack::Source;
use lemonfiber_fixtures::confined::Keyed;
use lemonfiber_fixtures::http::Answer;
use lemonfiber_fixtures::support::Reporting;

/// The port every adapter listens on in its container, which the bundle declares for each.
pub const PORT: u16 = 8080;

/// The key every adapter is asked with.
pub const KEY: &str = "the-adapter-key";

/// The least minor of each contract the core asks for more of than a pinned plugin may
/// declare yet, so a test meets the contract as the core speaks it.
const AT_LEAST: [(&str, u32, u32); 5] = [
    ("identity.source", 1, 3),
    ("invite.decline", 1, 1),
    ("library.curate", 1, 11),
    ("request.intake", 1, 4),
    ("subtitles.fetch", 1, 2),
];

/// A first-party plugin whose adapter stands in front of a service moved out of the
/// stack.
#[derive(Debug, Clone, Copy)]
pub struct Adapted {
    /// The plugin the service moved into.
    pub plugin: &'static str,
    /// The plugin's service speaking the moved service's contracts.
    pub adapter: &'static str,
    /// The port the engine says the adapter is published on, on the host's loopback.
    pub port: u16,
}

/// `placed` stating that it offers every operation of each contract it speaks up to the minor it
/// declares, where its own manifest states nothing.
pub fn stating(placed: &mut lemonfiber_core::plugin::Placed) {
    if !placed.offers.is_empty() {
        return;
    }
    for held in lemonfiber_contract::capabilities::all() {
        let declared = lemonfiber_contract::declared_minor(&placed.speaks, held.name, held.major);
        let Some(minor) = declared else {
            continue;
        };
        let operations = held
            .operations
            .iter()
            .filter(|operation| operation.since <= minor)
            .map(|operation| operation.name.to_owned())
            .collect();
        placed.offers.insert(
            lemonfiber_contract::spoken(held.name, held.major),
            lemonfiber_contract::Offered {
                operations,
                ..lemonfiber_contract::Offered::default()
            },
        );
    }
}

/// `placed` speaking `speaks`, and stating every operation of it as [`stating`] does.
pub fn restated(placed: &mut lemonfiber_core::plugin::Placed, speaks: Vec<String>) {
    placed.speaks = speaks;
    placed.offers.clear();
    stating(placed);
}

impl Adapted {
    /// The plugin as the bundle pins it, recorded as installed from its embedded tree, each
    /// contract in [`AT_LEAST`] declared at no less than the minor named there.
    #[must_use]
    pub fn installed(self) -> Option<Installed> {
        let mut installed = lemonfiber_bundled::PINNED
            .iter()
            .find(|one| one.first_party.plugin == self.plugin)
            .and_then(recorded)?;
        for placed in &mut installed.services {
            for (capability, major, minor) in AT_LEAST {
                let declared =
                    lemonfiber_contract::declared_minor(&placed.speaks, capability, major);
                if declared.is_some_and(|declared| declared < minor) {
                    let earlier = |spoken: &String| {
                        lemonfiber_contract::speaks(std::slice::from_ref(spoken), capability, major)
                    };
                    placed.speaks.retain(|spoken| !earlier(spoken));
                    placed.speaks.push(format!("{capability}@{major}.{minor}"));
                }
            }
        }
        for placed in &mut installed.services {
            stating(placed);
        }
        Some(installed)
    }

    /// The port the adapter speaks its contracts on in its container, as the bundle declares
    /// it.
    #[must_use]
    pub fn contract(self) -> u16 {
        self.placed()
            .and_then(|placed| placed.contract_port())
            .unwrap_or(PORT)
    }

    /// The port the adapter listens on in its container, as the bundle declares it.
    #[must_use]
    pub fn listens(self) -> Option<u16> {
        self.placed().and_then(|placed| placed.listens)
    }

    /// The digest the adapter's image is pinned by, as the bundle declares it.
    #[must_use]
    pub fn digest(self) -> Option<String> {
        self.placed().map(|placed| placed.digest)
    }

    /// The adapter as the plugin's record places it.
    fn placed(self) -> Option<lemonfiber_core::plugin::Placed> {
        self.installed().and_then(|installed| {
            installed
                .services
                .into_iter()
                .find(|placed| placed.service == self.adapter)
        })
    }

    /// The engine's account of the adapter running healthy, published on its port.
    #[must_use]
    pub fn running(self) -> Reporting {
        running(&[self])
    }

    /// The adapter as the core asks it over `http`, on the loopback port it is published
    /// on and under [`KEY`].
    #[must_use]
    pub fn contracted(
        self,
        http: Arc<dyn lemonfiber_core::ports::http::Http>,
    ) -> lemonfiber_contract::Contracted {
        lemonfiber_contract::Contracted::new(
            http,
            format!("http://127.0.0.1:{}", self.port),
            self.adapter,
            KEY,
        )
        .declaring(
            &self
                .placed()
                .map(|placed| placed.speaks)
                .unwrap_or_default(),
        )
    }

    /// Where `operation` of `capability` is asked of this adapter in `major`, on the
    /// loopback port it is published on, held for as long as a test runs.
    #[must_use]
    pub fn at(self, capability: &str, major: u32, operation: &str) -> &'static str {
        Box::leak(
            format!(
                "127.0.0.1:{}{}",
                self.port,
                lemonfiber_contract::path(capability, major, operation)
            )
            .into_boxed_str(),
        )
    }

    /// Where the adapter's key is written in `ctx`'s stack: nothing where `ctx` names no
    /// stack directory.
    #[must_use]
    pub fn key_at(self, ctx: &Ctx) -> Option<std::path::PathBuf> {
        let project = match ctx.stack {
            Source::External(path) => Some(path.to_path_buf()),
            Source::Embedded(_) => ctx.settings.stack_dir.clone(),
        }?;
        Some(lemonfiber_core::plugin::key_file(&project, self.adapter))
    }

    /// `ctx`'s stack with the service moved in: the plugin recorded beside the env file its
    /// settings name, with every plugin recorded there before, and the adapter keyed where
    /// its configuration is written. The register is left alone where `ctx` names no env
    /// file, and the key where it names no stack directory.
    pub fn moved_in(self, ctx: &Ctx) {
        self.keyed_where_written(ctx);
        self.recorded(ctx);
    }

    /// [`Self::moved_in`] with `installed` recorded in the plugin's place, over whatever was
    /// recorded for it before.
    pub fn moved_in_as(self, ctx: &Ctx, installed: Installed) {
        self.keyed_where_written(ctx);
        kept_beside(ctx, |register| {
            register.forget(&installed.plugin);
            let _ = register.record(installed);
        });
    }

    /// The adapter keyed where its configuration is written in `ctx`'s stack: nothing where
    /// `ctx` names no stack directory.
    fn keyed_where_written(self, ctx: &Ctx) {
        if let Some(key) = self.key_at(ctx) {
            let _ = std::fs::create_dir_all(key.parent().unwrap_or(&key));
            let _ = std::fs::write(&key, KEY);
        }
    }

    /// The plugin recorded beside the env file `ctx`'s settings name, in a directory made
    /// for it where none is yet, with every plugin recorded there before, its adapter keyed
    /// nowhere. Nothing where `ctx` names no env file.
    pub fn recorded(self, ctx: &Ctx) {
        recorded_beside(ctx, self.installed());
    }

    /// The plugin's manifest kept beside the env file `ctx`'s settings name, as installing
    /// it keeps one, from the copy the bundle pins. Nothing where `ctx` names no env file.
    pub fn kept(self, ctx: &Ctx) {
        let (Some(into), Some(pinned)) = (
            ctx.settings.env_file.as_deref().map(|env| {
                env.with_file_name(lemonfiber_core::config::paths::STARTING_KEPT)
                    .join(self.plugin)
            }),
            lemonfiber_bundled::PINNED
                .iter()
                .find(|one| one.first_party.plugin == self.plugin),
        ) else {
            return;
        };
        let _ = std::fs::create_dir_all(&into);
        let _ = std::fs::write(into.join(lemonfiber_bundle::MANIFEST), pinned.copy);
    }

    /// `key` written as the request gate's key on the adapter, in the stack at `project`.
    pub fn gate_key(self, project: &std::path::Path, key: &str) {
        let at = lemonfiber_core::plugin::key_file(project, self.adapter)
            .with_file_name(lemonfiber_contract::adapter::REQUEST_KEY_FILE);
        let _ = std::fs::create_dir_all(at.parent().unwrap_or(project));
        let _ = std::fs::write(at, format!("{key}\n"));
    }

    /// Each secret the plugin mints held as `value` in the secret store beside the env file
    /// `ctx`'s settings name, beside everything held there before, the store stamped as an
    /// earlier lemonfiber wrote it. Nothing where `ctx` names no env file.
    pub fn minted(self, ctx: &Ctx, value: &str) {
        let secrets = ctx
            .settings
            .env_file
            .as_deref()
            .map(|env| env.with_file_name(lemonfiber_core::config::paths::SECRETS));
        for (at, installed) in secrets.into_iter().zip(self.installed()) {
            let mut held: serde_json::Map<String, serde_json::Value> = std::fs::read_to_string(&at)
                .ok()
                .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
                .and_then(|store| store.get("held")?.as_object().cloned())
                .unwrap_or_default();
            held.extend(
                installed
                    .declared
                    .secrets
                    .iter()
                    .filter(|one| one.minted)
                    .map(|secret| {
                        (
                            format!(
                                "{}{}{}",
                                self.plugin,
                                lemonfiber_manifest::container::NAMESPACED,
                                secret.id
                            ),
                            serde_json::json!({ "value": value, "from": "minted", "at": 0 }),
                        )
                    }),
            );
            let store = serde_json::json!({ "schema": 1, "written_by": "0.0.0", "held": held });
            let _ = std::fs::create_dir_all(at.parent().unwrap_or(&at));
            let _ = std::fs::write(&at, store.to_string());
        }
    }

    /// `ctx` reaching the moved service: [`Self::moved_in`], with the engine saying the
    /// adapter runs as [`Self::running`] does.
    #[must_use]
    pub fn reaching(self, mut ctx: Ctx) -> Ctx {
        ctx.seams.engine = Arc::new(self.running());
        self.moved_in(&ctx);
        ctx
    }

    /// `ctx` asking the moved service through fillers it was handed, wherever their stack
    /// is written: the engine saying the adapter runs as [`Self::running`] does, and the
    /// adapter's key held wherever its configuration directory is.
    #[must_use]
    pub fn asking(self, mut ctx: Ctx) -> Ctx {
        ctx.seams.engine = Arc::new(self.running());
        ctx.seams.confined = holding_keys(Arc::clone(&ctx.seams.confined), &[self.adapter]);
        ctx
    }

    /// `ctx` with the service moved in without writing to its stack, for a stack directory
    /// tests share: [`Self::recorded`], and the adapter's key held wherever its
    /// configuration directory is. The engine stays `ctx`'s own.
    #[must_use]
    pub fn keyed(self, mut ctx: Ctx) -> Ctx {
        ctx.seams.confined = holding_keys(Arc::clone(&ctx.seams.confined), &[self.adapter]);
        self.recorded(&ctx);
        ctx
    }

    /// `ctx` with the service moved in wherever its stack is written: [`Self::moved_in`],
    /// and the adapter's key held wherever its configuration directory is. The engine
    /// stays `ctx`'s own, which says the adapter runs where it holds [`Self::running`].
    #[must_use]
    pub fn keyed_in(self, mut ctx: Ctx) -> Ctx {
        ctx.seams.confined = holding_keys(Arc::clone(&ctx.seams.confined), &[self.adapter]);
        self.moved_in(&ctx);
        ctx
    }
}

/// `pinned` recorded as installed from its embedded tree.
fn recorded(pinned: &lemonfiber_bundled::Pinned) -> Option<Installed> {
    let manifest = lemonfiber_plugin::Manifest::from_toml(pinned.copy).ok()?;
    let mut installed = Installed::of(&manifest);
    pinned
        .first_party
        .manifest
        .clone_into(&mut installed.manifest);
    pinned.first_party.tree.clone_into(&mut installed.tree);
    Some(installed)
}

/// Every part the bundle pins as installed, each recorded as installed from its embedded
/// tree: the stack with every part moved into its plugin.
#[must_use]
pub fn installed_parts() -> Vec<Installed> {
    lemonfiber_bundled::PINNED
        .iter()
        .filter(|pinned| pinned.stage == Some(lemonfiber_bundled::Stage::Installed))
        .filter_map(recorded)
        .collect()
}

/// Every part the bundle installs recorded beside the env file `ctx`'s settings name, with
/// every plugin recorded there before. Nothing where `ctx` names no env file.
pub fn parts_recorded(ctx: &Ctx) {
    recorded_beside(ctx, installed_parts());
}

/// Each of `installed` recorded beside the env file `ctx`'s settings name, in a directory
/// made for it where none is yet, with every plugin recorded there before.
fn recorded_beside(ctx: &Ctx, installed: impl IntoIterator<Item = Installed>) {
    kept_beside(ctx, |register| {
        for one in installed {
            let _ = register.record(one);
        }
    });
}

/// The register kept beside the env file `ctx`'s settings name, in a directory made for it
/// where none is yet, as `change` leaves it. Nothing where `ctx` names no env file.
fn kept_beside(ctx: &Ctx, change: impl FnOnce(&mut Register)) {
    let Some(kept) = ctx
        .settings
        .env_file
        .as_deref()
        .map(|env| env.with_file_name(lemonfiber_core::config::paths::PLUGINS))
    else {
        return;
    };
    let mut register = std::fs::read_to_string(&kept)
        .ok()
        .and_then(|text| Register::parse(&text).ok())
        .unwrap_or_else(Register::empty);
    change(&mut register);
    let _ = std::fs::create_dir_all(kept.parent().unwrap_or(&kept));
    let _ = std::fs::write(&kept, register.to_json().unwrap_or_default());
}

/// The engine's account of every one of `adapted` running healthy, each published on its
/// own port of the host's loopback, forwarded to the port it speaks its contracts on.
#[must_use]
pub fn running(adapted: &[Adapted]) -> Reporting {
    let adapters: Vec<&str> = adapted.iter().map(|one| one.adapter).collect();
    let forwarded: Vec<(&str, &str, u16, u16)> = adapted
        .iter()
        .map(|one| (one.adapter, "127.0.0.1", one.port, one.contract()))
        .collect();
    Reporting::holding(&adapters, Lifecycle::Running, Health::Healthy).forwarding(&forwarded)
}

/// `ctx` asking every one of `adapted` through fillers it was handed, wherever their stack
/// is written: the engine saying each runs as [`running`] does, and each one's key held
/// wherever its configuration directory is.
#[must_use]
pub fn asking(mut ctx: Ctx, adapted: &[Adapted]) -> Ctx {
    let adapters: Vec<&str> = adapted.iter().map(|one| one.adapter).collect();
    ctx.seams.engine = Arc::new(running(adapted));
    ctx.seams.confined = holding_keys(Arc::clone(&ctx.seams.confined), &adapters);
    ctx
}

/// `ctx` reaching every one of `adapted` moved in: each recorded beside the env file its
/// settings name and keyed where its configuration is written, with the engine saying
/// each runs as [`running`] does.
#[must_use]
pub fn reaching(mut ctx: Ctx, adapted: &[Adapted]) -> Ctx {
    ctx.seams.engine = Arc::new(running(adapted));
    for one in adapted {
        one.moved_in(&ctx);
    }
    ctx
}

/// The operation of `capability` `request` asks, where it asks one.
#[must_use]
pub fn operation<'r>(request: &'r Request, capability: &str, major: u32) -> Option<&'r str> {
    let prefix = lemonfiber_contract::path(capability, major, "");
    let at = request.url.find(&prefix)?;
    request.url.get(at + prefix.len()..)
}

/// What an adapter serving a call answers on the wire.
#[must_use]
pub fn responded(served: Result<wire::Answer, wire::Refusal>) -> Response {
    match served {
        Ok(wire::Answer::Json(body)) => Response {
            status: 200,
            headers: Vec::new(),
            body: String::from_utf8(body).unwrap_or_default(),
        },
        Ok(wire::Answer::Reset) => Response {
            status: wire::RESET,
            headers: Vec::new(),
            body: String::new(),
        },
        Err(refusal) => Response {
            status: refusal.kind.status(),
            headers: vec![("Content-Type".to_owned(), wire::PROBLEM.to_owned())],
            body: serde_json::to_string(&refusal).unwrap_or_default(),
        },
    }
}

/// Where `operation` of `capability` is asked in `major`, held for as long as a test runs.
#[must_use]
pub fn path_of(capability: &str, major: u32, operation: &str) -> &'static str {
    Box::leak(lemonfiber_contract::path(capability, major, operation).into_boxed_str())
}

/// Where `operation` of `owner.claim` is asked, of whichever adapter speaks it.
#[must_use]
pub fn claiming(operation: &str) -> &'static str {
    path_of(claim::CAPABILITY, claim::MAJOR, operation)
}

/// The route answering `owner.claim`'s `operation` with `owner`.
#[must_use]
pub fn held_by(operation: &str, owner: Owner) -> (&'static str, Answer) {
    (claiming(operation), answered(&owner))
}

/// What was asked at `at` in `sent`, in order.
#[must_use]
pub fn asked_at(sent: &[Request], at: &str) -> Vec<serde_json::Value> {
    sent.iter()
        .filter(|request| request.url.ends_with(at))
        .filter_map(|request| serde_json::from_str(request.body.as_deref()?).ok())
        .collect()
}

/// `value` as an adapter answers it over its contracts.
#[must_use]
pub fn answered<T: serde::Serialize>(value: &T) -> Answer {
    Answer::reply(200, serde_json::to_string(value).unwrap_or_default())
}

/// What an adapter answers a call it refuses for `kind`, as the contract declares a
/// refusal.
#[must_use]
pub fn refused(kind: lemonfiber_contract::wire::Kind) -> Answer {
    let refusal = lemonfiber_contract::wire::Refusal::new(kind, "refused in a test");
    Answer::served(
        kind.status(),
        lemonfiber_contract::wire::PROBLEM,
        serde_json::to_string(&refusal).unwrap_or_default(),
    )
}

/// What an adapter answers a call while its upstream is not answering.
#[must_use]
pub fn unavailable() -> Answer {
    refused(lemonfiber_contract::wire::Kind::Unavailable)
}

/// What an adapter answers a call its upstream answered by refusing.
#[must_use]
pub fn refusing() -> Answer {
    refused(lemonfiber_contract::wire::Kind::Refused)
}

/// What an adapter answers a write it took.
#[must_use]
pub fn taken() -> Answer {
    Answer::reply(204, "")
}

/// A disk holding [`KEY`] for each of its services wherever that service's configuration
/// directory is, and reading every other file as `inner` does: for a stack whose directory
/// a test cannot write.
#[must_use]
pub fn holding_keys(inner: Arc<dyn Confined>, services: &[&str]) -> Arc<Keyed> {
    Keyed::holding(inner, services, lemonfiber_contract::adapter::KEY_FILE, KEY)
}

/// Whether the engine's account `reporting` lists `adapter` healthy and published on
/// [`PORT`], where its answer is ready at once.
#[cfg(test)]
pub(crate) fn runs_on_the_adapters_port(reporting: &Reporting, adapter: &str) -> bool {
    use lemonfiber_core::ports::docker::Engine as _;
    use std::future::Future as _;
    let mut asked = std::pin::pin!(reporting.list("lemonfiber"));
    matches!(
        asked.as_mut().poll(&mut std::task::Context::from_waker(std::task::Waker::noop())),
        std::task::Poll::Ready(Ok(listed)) if listed.iter().any(|one| one.service == adapter
            && one.health == Health::Healthy
            && one.published.iter().any(|at| at.port == PORT))
    )
}

#[cfg(test)]
#[path = "adapted/tests.rs"]
mod tests;
