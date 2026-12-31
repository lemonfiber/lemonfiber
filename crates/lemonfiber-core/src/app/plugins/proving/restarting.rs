//! The upstream an installing adapter fronts, started again where it takes a claim only
//! once it restarts.

use std::path::Path;

use crate::app::Ctx;
use crate::plugin::Installed;

/// The upstream an installing adapter fronts, started again through the plugin's own
/// Compose invocation where the one gate passes it, the adapter waited on until it says
/// the upstream answers.
pub(in crate::app::plugins) struct Restarted<'a> {
    pub(in crate::app::plugins) ctx: &'a Ctx,
    pub(in crate::app::plugins) stack: &'a Path,
    pub(in crate::app::plugins) installed: &'a Installed,
    pub(in crate::app::plugins) placed: &'a crate::plugin::Placed,
    pub(in crate::app::plugins) adapter: &'a lemonfiber_contract::Contracted,
}

#[async_trait::async_trait]
impl crate::seed::run::owning::Restarts for Restarted<'_> {
    async fn restarted(&self) -> Result<(), crate::ports::service::Failure> {
        let upstream = self
            .installed
            .upstream_of(self.placed)
            .unwrap_or(self.placed)
            .service
            .clone();
        let refused = |detail: String| crate::ports::service::Failure::Refused {
            service: upstream.clone(),
            detail,
        };
        let starting = |id: &String| *id == upstream;
        crate::app::engine::grounded::over_a_plugin(self.ctx, self.installed, starting)
            .await
            .map_err(|refusal| refused(refusal.summary))?;
        let restart = crate::stack::compose::Action::Restart(vec![upstream.clone()]);
        let proving = crate::app::engine::Chooser::Proving;
        crate::app::engine::admitted(self.ctx, &restart, Some(self.installed), proving)
            .and_then(|()| {
                crate::app::engine::before(self.ctx, &restart, std::slice::from_ref(&upstream))
            })
            .map_err(|refusal| refused(refusal.summary))?;
        crate::app::project::created_anew(self.ctx, std::slice::from_ref(&upstream))
            .await
            .map_err(|refusal| refused(refusal.summary))?;
        let addressed = super::Addressed::of(self.ctx, self.installed);
        let command = super::invocation(self.ctx, &addressed, self.stack, &restart);
        let again = std::slice::from_ref(&upstream);
        let launch =
            crate::app::engine::launching::Launch::of_a_plugin(self.ctx, self.installed, again);
        let ran = (launch.run(&command).await)
            .and_then(crate::app::engine::launching::Launched::whole)
            .map_err(|refusal| refused(refusal.summary))?;
        match ran {
            Ok(output) if output.succeeded() => {
                crate::app::project::behind::rejoined(self.ctx, again).await;
            }
            Ok(refusing) => {
                return Err(refused(format!(
                    "the container engine refused to start it again: {}",
                    refusing.stderr.trim()
                )))
            }
            Err(why) => return Err(refused(why.to_string())),
        }
        crate::seed::run::answering(self.ctx, self.adapter).await;
        Ok(())
    }
}
