use crate::app::{Ctx, Outcome, Settling};
use crate::credential::{Propagation, Reach};
use crate::error::{Diagnose, Problem};
use crate::model::SettingsReport;
use crate::plugin::{Holding, Installed};

use super::changing::{self, Asked};
use super::codes::Codes;
use super::{restarting, Resolved};

pub(crate) async fn settings(ctx: &Ctx, asked: &Settling) -> Result<Outcome, Box<Problem>> {
    let asked = match asked {
        Settling::Read => return listing(ctx).map(Outcome::Settings),
        Settling::Set { values, agreement } => Asked {
            changing: values
                .iter()
                .map(|(setting, value)| (setting.as_str(), Some(value.as_str())))
                .collect(),
            agreement: agreement.as_deref(),
        },
        Settling::Secret { secret, value } => {
            return super::entering::entered(ctx, secret, value)
                .await
                .map(Outcome::Settings);
        }
        Settling::Clear {
            settings,
            agreement,
        } => Asked {
            changing: settings
                .iter()
                .map(|setting| (setting.as_str(), None))
                .collect(),
            agreement: agreement.as_deref(),
        },
    };
    changing::changed(ctx, &asked).await.map(Outcome::Settings)
}

/// Every setting and secret the services read, as `lemonfiber settings` lists them.
///
/// # Errors
///
/// Where the stack's manifest or the record of what is installed cannot be read.
pub(crate) fn listing(ctx: &Ctx) -> Result<SettingsReport, Box<Problem>> {
    let manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|err| Box::new(err.problem()))?;
    let register = crate::app::plugins::read(ctx)?;
    Ok(super::listing::report(
        ctx,
        &manifest,
        register.installed(),
        None,
    ))
}

/// Every service held back until the operator gives what it needs to start, each with
/// what it waits for: the stack's and every installed plugin's, and each running through
/// one of them.
pub(crate) fn waiting(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    installed: &[Installed],
) -> Vec<crate::model::Waiting> {
    waiting_after(ctx, manifest, installed, &std::collections::BTreeMap::new())
}

/// This machine's services held back, read each time they are asked after.
pub(crate) struct HeldBack {
    /// Where the record of what is installed, the settings and the secrets are read.
    ctx: Ctx,
    /// The stack's manifest.
    manifest: lemonfiber_manifest::Manifest,
}

impl HeldBack {
    /// The services held back of `manifest`'s and every installed plugin's, read through
    /// `ctx`.
    pub(crate) fn of(ctx: &Ctx, manifest: &lemonfiber_manifest::Manifest) -> Self {
        Self {
            ctx: ctx.clone(),
            manifest: manifest.clone(),
        }
    }
}

#[async_trait::async_trait]
impl crate::doctor::waiting::Holds for HeldBack {
    async fn waiting(&self) -> Result<Vec<crate::model::Waiting>, ()> {
        let register = crate::app::plugins::read(&self.ctx).map_err(|_| ())?;
        Ok(waiting(&self.ctx, &self.manifest, register.installed()))
    }
}

/// This machine's secrets handed to a service, read each time they are asked after.
pub(crate) struct Handed(Ctx);

impl Handed {
    /// Those of the secrets kept beside the settings `ctx` reads.
    pub(crate) fn of(ctx: &Ctx) -> Self {
        Self(ctx.clone())
    }
}

impl crate::doctor::owed::Owes for Handed {
    fn owed(&self) -> Vec<(String, super::Shown)> {
        super::Stores::of(&self.0)
            .secrets
            .owed()
            .map(|(name, owed)| (name.to_owned(), owed))
            .collect()
    }
}

/// Each service of `manifest`'s and `installed`'s held back while the operator has given
/// nothing it waits for, or with one that is: each a start holds back until the operator
/// gives what it needs, whether or not it is given now.
pub(crate) fn holdable(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    installed: &[Installed],
) -> Vec<String> {
    let topology = crate::app::project::placed_on(ctx, manifest, installed);
    let codes = Codes::of(ctx, installed);
    super::held_back(
        manifest,
        installed,
        &|_| None,
        &|name| codes.settled(name),
        &topology,
    )
    .into_iter()
    .map(|held| held.service)
    .collect()
}

/// One code a part of what is installed waits for.
pub(crate) struct Awaited {
    /// The plugin the part is one of.
    pub(crate) installed: Installed,
    /// The code, by its name in the secret store.
    pub(crate) setting: String,
    /// Where it is shown.
    pub(crate) why: String,
    /// Each service that waits for it.
    pub(crate) services: Vec<String>,
}

/// Each code a part of what is installed waits for; none where what is installed cannot be
/// read.
pub(crate) fn awaited(ctx: &Ctx) -> Vec<Awaited> {
    let register = crate::app::plugins::read_or_empty(ctx);
    let codes = Codes::of(ctx, register.installed());
    let mut awaited = Vec::new();
    for one in register.installed() {
        for secret in &one.declared.secrets {
            let setting = super::named(&one.plugin, &secret.id);
            if codes.held(&setting, || true) {
                continue;
            }
            let services = one.services.iter();
            awaited.push(Awaited {
                installed: one.clone(),
                setting,
                why: secret.why.clone(),
                services: services
                    .filter(|placed| one.codes(placed).contains(&secret.id))
                    .map(|placed| placed.service.clone())
                    .collect(),
            });
        }
    }
    awaited
}

/// Each service of what is installed that waits for the code its part is claimed with.
pub(crate) fn uncoded(ctx: &Ctx) -> Vec<String> {
    awaited(ctx)
        .into_iter()
        .flat_map(|one| one.services)
        .collect()
}

/// The services [`waiting`] holds back once `changing` is recorded.
pub(super) fn waiting_after(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    installed: &[Installed],
    changing: &std::collections::BTreeMap<&str, Option<&str>>,
) -> Vec<crate::model::Waiting> {
    held_back_once(ctx, manifest, installed, changing, None)
}

/// The services [`waiting`] holds back while the secret `missing` holds no value.
pub(super) fn waiting_without(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    installed: &[Installed],
    missing: &str,
) -> Vec<crate::model::Waiting> {
    held_back_once(
        ctx,
        manifest,
        installed,
        &std::collections::BTreeMap::new(),
        Some((missing, false)),
    )
}

/// The services [`waiting`] holds back once the secret `entered` holds a value.
pub(super) fn waiting_entered(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    installed: &[Installed],
    entered: &str,
) -> Vec<crate::model::Waiting> {
    held_back_once(
        ctx,
        manifest,
        installed,
        &std::collections::BTreeMap::new(),
        Some((entered, true)),
    )
}

/// The services held back once `changing` is recorded and `one`, where a secret is named, holds
/// a value or holds none, as it says.
fn held_back_once(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    installed: &[Installed],
    changing: &std::collections::BTreeMap<&str, Option<&str>>,
    one: Option<(&str, bool)>,
) -> Vec<crate::model::Waiting> {
    let stores = super::Stores::of(ctx);
    let setting = |name: &str| match changing.get(name) {
        Some(value) => value.map(str::to_owned),
        None => stores.settings.value(name).map(str::to_owned),
    };
    let topology = crate::project::topology(
        manifest,
        installed,
        &crate::app::targets::chosen_fillers(ctx),
        crate::app::project::pinned(ctx).is_some(),
        &setting,
    );
    let codes = Codes::of(ctx, installed);
    let held = |name: &str| match one {
        Some((named, holds)) if named == name => holds || codes.settled(name),
        _ => codes.held(name, || stores.secrets.value(name).is_some()),
    };
    let mut waiting = super::held_back(manifest, installed, &setting, &held, &topology);
    for want in waiting.iter_mut().flat_map(|one| &mut one.wants) {
        recoded(ctx, installed, want);
    }
    waiting
}

/// `want`, where it is a code, saying too how a part that is somebody else's is claimed anew.
fn recoded(ctx: &Ctx, installed: &[Installed], want: &mut crate::model::Wanted) {
    let crate::model::Wanted::Secret {
        secret,
        shown: Some(shown),
    } = want
    else {
        return;
    };
    let stack = crate::app::project::directory(ctx);
    let declared = |one: &Installed, id: &str| *secret == super::named(&one.plugin, id);
    let freed = installed.iter().find_map(|one| {
        let mut codes = one.declared.secrets.iter();
        let part = &codes.find(|code| declared(one, &code.id))?.of;
        let placed = one.services.iter().find(|placed| placed.service == *part)?;
        crate::plugin::Accounts::of(one, placed, stack.as_deref()?)?.recoded(placed.called())
    });
    shown.extend(freed.map(|freed| format!(": {freed}")));
}

pub(crate) async fn crossed(ctx: &Ctx, setting: &str) -> Vec<Propagation> {
    let Ok(register) = crate::app::plugins::read(ctx) else {
        return Vec::new();
    };
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok();
    let resolved = Resolved::of(ctx, manifest.as_ref(), register.installed());
    reached(ctx, setting, register.installed(), &resolved).await
}

pub(crate) async fn reached(
    ctx: &Ctx,
    setting: &str,
    installed: &[Installed],
    resolved: &Resolved,
) -> Vec<Propagation> {
    let (services, unwritten) = reread_by(
        ctx,
        &Holding::Crossing(setting.to_owned()),
        installed,
        resolved,
    );
    restarted_with(ctx, &services, unwritten).await
}

/// Every service whose secrets file reads `holding`.
///
/// # Errors
///
/// Where the record of what is installed cannot be read.
pub(crate) fn readers_of(ctx: &Ctx, holding: &Holding) -> Result<Vec<String>, Box<Problem>> {
    let register = crate::app::plugins::read(ctx)?;
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok();
    let resolved = Resolved::of(ctx, manifest.as_ref(), register.installed());
    Ok(holding_it(
        manifest.as_ref(),
        register.installed(),
        &resolved,
        holding,
    ))
}

/// Every service of `manifest`'s and `installed`'s whose secrets file reads `holding`.
fn holding_it(
    manifest: Option<&lemonfiber_manifest::Manifest>,
    installed: &[Installed],
    resolved: &Resolved,
    holding: &Holding,
) -> Vec<String> {
    super::files::every_file(manifest, installed, resolved)
        .into_iter()
        .filter(|(_, _, variables)| {
            variables
                .iter()
                .any(|variable| variable.holding == *holding)
        })
        .map(|(service, _, _)| service)
        .collect()
}

/// Every service whose secrets file reads `holding`, each such file written again with
/// what is held now, and why they could not be written where they could not.
pub(crate) fn reread_by(
    ctx: &Ctx,
    holding: &Holding,
    installed: &[Installed],
    resolved: &Resolved,
) -> (Vec<String>, Option<String>) {
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok();
    let services = holding_it(manifest.as_ref(), installed, resolved, holding);
    if services.is_empty() {
        return (services, None);
    }
    let unwritten = super::files::reread(ctx, manifest.as_ref(), installed, resolved, holding)
        .err()
        .map(|why| why.to_string());
    (services, unwritten)
}

/// How far a value written into the secrets files of `services` reached each of them:
/// each running one restarted to read it, unless the files could not be written for
/// `unwritten`, and each named as not reached where what runs could not be read.
pub(crate) async fn restarted_with(
    ctx: &Ctx,
    services: &[String],
    unwritten: Option<String>,
) -> Vec<Propagation> {
    if services.is_empty() {
        return Vec::new();
    }
    let running = restarting::running(ctx, services).await;
    let unrestarted = match (&unwritten, &running) {
        (None, Ok(running)) => restarting::restarted(ctx, running).await,
        _ => None,
    };
    services
        .iter()
        .map(|service| {
            let ran = running
                .as_ref()
                .is_ok_and(|running| running.contains(service));
            let reach = match (&unwritten, &running, &unrestarted) {
                (Some(why), ..) => Reach::Failed {
                    detail: why.clone(),
                },
                (None, Err(why), _) => Reach::Failed {
                    detail: restarting::unseen(service, why),
                },
                (None, Ok(_), Some(why)) if ran => Reach::Failed {
                    detail: why.clone(),
                },
                (None, Ok(_), None) if ran => Reach::Updated,
                (None, Ok(_), _) => Reach::Pending {
                    detail: restarting::starting(service),
                },
            };
            Propagation {
                consumer: service.clone(),
                reach,
            }
        })
        .collect()
}
