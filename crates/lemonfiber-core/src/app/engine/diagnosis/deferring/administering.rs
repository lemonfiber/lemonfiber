//! Whether the media server takes the administrator's password lemonfiber holds, built when it
//! runs.

use crate::app::Ctx;
use crate::doctor::administrator::{Administrator, AdministratorCheck, OnRecord};
use crate::doctor::deferred::Deferred;
use crate::doctor::{Category, Check, CHECK_BUDGET};

/// Whether the media server takes the administrator's password lemonfiber holds, built when
/// it runs, so the media server is asked over its contract.
pub(in crate::app::engine::diagnosis) fn administrator(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
) -> Deferred {
    let (ctx, manifest) = (ctx.clone(), manifest.clone());
    Deferred::new(Category::Credentials, CHECK_BUDGET, move || {
        let (ctx, manifest) = (ctx.clone(), manifest.clone());
        async move {
            Box::new(AdministratorCheck::new(administered(&ctx, &manifest).await)) as Box<dyn Check>
        }
    })
}

/// The media server's administrator as lemonfiber holds the password of it, or nothing
/// where it holds none: asking the media server only where it is not on record that it
/// takes none of them.
async fn administered(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
) -> Option<Administrator> {
    let server = crate::app::targets::hosted(ctx, manifest).filter(|server| !server.claimed())?;
    let setting = &server.setting;
    let on_record = if crate::app::credentials::pending::is_refused(ctx, setting) {
        OnRecord::Neither
    } else {
        server.recorded_password(ctx)?;
        if ctx.asker.is_nobody() && crate::app::targets::last_refused(ctx, setting) {
            OnRecord::Refused
        } else {
            OnRecord::Nothing
        }
    };
    let asked = match on_record {
        OnRecord::Nothing => server.identifying(ctx).await,
        OnRecord::Neither | OnRecord::Refused => None,
    };
    Some(Administrator {
        id: server.id().to_owned(),
        name: server.name().to_owned(),
        account: server.administrator()?.to_owned(),
        setting: server.setting.clone(),
        on_record,
        asked,
        ctx: ctx.clone(),
        earlier: crate::app::targets::replaced_secret(ctx, &server.setting).map(|_| server),
    })
}
