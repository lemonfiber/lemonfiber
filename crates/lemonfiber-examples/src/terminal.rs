//! What the command line asks the core for itself: whether a walkthrough is worth taking,
//! the logs read, what is still coming down, how the web surface is served, a new
//! password for it, another administrator's new password, and a rehearsed wake of the hourly
//! upkeep.

use lemonfiber_core::app::{Command, ReadingLogs, Reissuing, dispatch};
use lemonfiber_core::companion::served::Served;
use lemonfiber_fixtures::passwords::another_password;
use lemonfiber_fixtures::typing::Typing;

use crate::Seen;
use crate::house::{MEMBER, administered};
use crate::world::World;

/// The port the web surface is served on.
const PORT: u16 = 8443;

/// The lines read from the end of each service's log.
const TAIL: u32 = 20;

/// Each command the command line dispatches for itself.
fn every_command() -> [Command; 5] {
    [
        Command::WalkthroughOffer,
        Command::Logs(ReadingLogs {
            forms: Vec::new(),
            services: Vec::new(),
            tail: TAIL,
            follow: false,
        }),
        Command::InFlight {
            forms: Vec::new(),
            services: Vec::new(),
        },
        Command::Served(Served {
            port: PORT,
            encrypted: true,
            network: false,
        }),
        Command::Password,
    ]
}

/// Every command the command line dispatches for itself answered, and what each said kept.
pub(crate) async fn every(seen: &mut Seen) -> Option<()> {
    let world = World::named("terminal");
    crate::companion::certified(&world.root().join("state").join("companion"));
    let ctx = world
        .ctx
        .clone()
        .with_asking(Typing::answering_each(vec![another_password()]));
    for command in every_command() {
        let answered = dispatch(command, &ctx).await;
        seen.dispatched(&world, answered.map(|outcome| outcome.envelope().to_json()));
    }
    let household = World::named("administrator").housing(administered());
    let reset = Command::Reissue(Reissuing::at_the_terminal(MEMBER.to_owned()));
    let shown = dispatch(reset, &household.ctx).await;
    seen.dispatched(
        &household,
        shown.map(|outcome| outcome.envelope().to_json()),
    );
    let woke = dispatch(Command::Upkeep, &ctx.rehearsing()).await;
    seen.dispatched(&world, woke.map(|outcome| outcome.envelope().to_json()));
    Some(())
}
