use lemonfiber_contract::capabilities::identity::source::Fills;

use super::{answered, bea, signed_in, signing_in, Household, Machine};
use crate::app::credentials::reinstating::{reinstated, Reinstated};
use crate::app::targets::{hosted, record_secret, recorded_secret, MediaServer};
use crate::ports::service::{Opening, Signed};
use crate::test_support::media;
use lemonfiber_fixtures::http::Fake;

/// The password that replaced the one the backup holds.
const IN_FORCE: &str = "in-force-now";

/// What the media server says to the password in force and to the one before it when a restore,
/// or the doctor's repair, puts the first back: it takes only the older one until then.
const RESTORED: [bool; 4] = [false, true, false, true];
const REPAIRED: [bool; 3] = [true, false, true];

/// The media server of `machine`.
fn server(machine: &Machine) -> MediaServer {
    let manifest = machine.ctx.stack.manifest().ok();
    let server = manifest.and_then(|manifest| hosted(&machine.ctx, &manifest));
    server.unwrap_or_else(|| unreachable!("the machine has a media server"))
}

/// The older password stays kept, so a backup that holds it goes back a second time too, also
/// after the doctor set the one in force on the media server in between.
#[tokio::test(start_paused = true)]
async fn the_same_backup_goes_back_twice_with_a_repair_in_between() {
    let house = Household::new();
    let then = vec![answered(&house.then)];
    let mut machine = Machine::answering("restored-twice", then.clone(), false);
    let setting = server(&machine).setting;
    assert!(record_secret(&machine.ctx, &setting, IN_FORCE, "test").is_ok());
    let (whoever, signed) = signing_in();
    let taken = [&RESTORED[..], &REPAIRED[..], &RESTORED[..]].concat();
    let says = |is_taken: bool| {
        let nobody = media::answered(&None::<Signed>);
        signed
            .first()
            .filter(|_| is_taken)
            .cloned()
            .unwrap_or(nobody)
    };
    let mut routes = media::household(&[], &bea(), &[]);
    routes.retain(|(path, _)| *path != media::identity("household"));
    routes.push((media::identity("household"), then));
    routes.push((whoever, taken.into_iter().map(says).collect()));
    routes.push(signed_in());
    let set = media::identity("replace_admin_password");
    routes.push((set, vec![media::taken()]));
    let tried = media::identity("opens_without_password");
    routes.push((tried, vec![media::answered(&Opening::Asks)]));
    machine.http = Fake::by_path_in_turn(routes);
    machine.ctx = machine.ctx.with_http(machine.http.clone());

    let first = machine.restored().await.household;
    let client = Box::pin(server(&machine).identifying(&machine.ctx)).await;
    let Some(client) = client else {
        unreachable!("the media server is asked over its contract")
    };
    let asked: &dyn Fills = client.as_ref();
    let repaired = reinstated(&machine.ctx, &server(&machine), asked).await;
    let second = machine.restored().await.household;

    assert!(
        matches!(repaired, Ok(Reinstated::Set { .. })),
        "{repaired:?}"
    );
    for done in [&first, &second] {
        assert_eq!(done.household_shut, None);
        assert!(done
            .household_noted
            .iter()
            .any(|one| one.because.contains("sign out the ones you do not know")));
    }
    let given: Vec<_> = media::asked(&machine.http.requests(), "replace_admin_password")
        .iter()
        .filter_map(|asked| Some(asked.get("replacement")?.as_str()?.to_owned()))
        .collect();
    assert_eq!(given, [IN_FORCE, IN_FORCE]);
    let kept = recorded_secret(&machine.ctx, &setting);
    assert_eq!(kept.as_deref(), Some(IN_FORCE));
}
