use super::super::{Compared, Unread, Was};
use super::{api_keys, endpoints, invitations, password, permissions, receivers};
use crate::admission::Credential;
use crate::instant::Instant;
use crate::keys::{Kept, Minter, Purpose, Record, Scope, Secret};
use crate::notify::backends;
use crate::plugin::{Grant, Installed, Owner, Register};
use crate::push;
use crate::test_support::letting::{
    a_renderer, a_renderer_let_through, letting, RENDERER, RENDERER_ADAPTER,
};

const NOW: Instant = Instant::from_seconds(1_800_000_000);

/// `value` as a record holds it.
fn bytes(value: &serde_json::Value) -> Vec<u8> {
    value.to_string().into_bytes()
}

/// What `compared` came to.
fn told(compared: Result<Compared, Unread>) -> Compared {
    match compared {
        Ok(compared) => compared,
        Err(why) => unreachable!("both are read: {why:?}"),
    }
}

/// The names in `compared`, with what became of each.
fn names(compared: &Compared) -> Vec<(&str, Was)> {
    let named = compared.names.iter();
    named.map(|one| (one.name.as_str(), one.was)).collect()
}

/// A record of what is installed that holds `installed`.
fn register(installed: Vec<Installed>) -> Vec<u8> {
    let mut register = Register::empty();
    for one in installed {
        assert!(register.record(one).is_ok());
    }
    register.to_json().unwrap_or_default().into_bytes()
}

/// What the record of what is installed `compared` leaves lets the renderer reach.
fn granted(compared: &Compared) -> Option<Vec<String>> {
    let text = String::from_utf8(compared.without.clone()?).ok()?;
    let register = Register::parse(&text).ok()?;
    let granted = &register.holds(RENDERER)?.granted;
    let reaching = granted.iter().filter_map(|grant| grant.reaching());
    Some(reaching.map(str::to_owned).collect())
}

#[test]
fn the_password_of_today_takes_the_place_of_another_one() {
    let set = |password: &str| {
        let random = lemonfiber_fixtures::ports::Chance::cycling();
        let set = Credential::set(password, &random).ok();
        set.map(|one| one.to_json().into_bytes())
            .unwrap_or_default()
    };
    let (ours, theirs) = (set("the one of today"), set("the one of then"));

    let differs = told(password(Some(&ours), &theirs, NOW));
    assert_eq!(differs.without, Some(ours.clone()));
    assert_eq!(differs.unnamed, 1);
    assert_eq!(told(password(Some(&ours), &ours, NOW)), Compared::default());
    let untold = told(password(None, &theirs, NOW));
    assert_eq!((untold.without, untold.unnamed), (None, 1));
    assert!(matches!(
        password(Some(b"{"), &theirs, NOW),
        Err(Unread::Now(_))
    ));
    assert!(matches!(
        password(Some(&ours), b"{", NOW),
        Err(Unread::Then(_))
    ));
}

/// A plugin installed now keeps of the backup's only what it still has, whatever the moment it
/// was granted at; one that is not installed now comes back without its approval to reach the core.
#[test]
fn a_permission_taken_away_since_is_left_out_and_named() {
    let then = register(vec![a_renderer_let_through()]);
    let one_left = Installed {
        granted: vec![letting(RENDERER, Some(99))],
        ..a_renderer()
    };

    let compared = told(permissions(Some(&register(vec![one_left])), &then, NOW));
    let approval = letting(RENDERER_ADAPTER, None).approval(RENDERER);
    let name = format!("{approval} ({RENDERER_ADAPTER})");
    assert_eq!(names(&compared), [(name.as_str(), Was::Removed)]);
    assert_eq!(granted(&compared), Some(vec![RENDERER.to_owned()]));

    let none_left = told(permissions(Some(&register(vec![a_renderer()])), &then, NOW));
    assert_eq!(granted(&none_left), Some(Vec::new()));
    assert_eq!(
        told(permissions(Some(&then), &then, NOW)),
        Compared::default()
    );
    let elsewhere = told(permissions(Some(&register(Vec::new())), &then, NOW));
    assert_eq!(granted(&elsewhere), Some(Vec::new()));
    assert!(names(&elsewhere).iter().all(|(_, was)| *was == Was::Untold));
    assert_eq!(elsewhere.names.len(), 2);
    let untold = told(permissions(None, &then, NOW));
    assert!(names(&untold).iter().all(|(_, was)| *was == Was::Untold));
    assert_eq!(untold.names.len(), 2);
}

#[test]
fn a_record_of_what_is_installed_that_cannot_be_read_is_told_apart_by_whose_it_is() {
    let then = register(vec![a_renderer()]);
    assert!(matches!(
        permissions(Some(b"{"), &then, NOW),
        Err(Unread::Now(_))
    ));
    for text in [b"{".as_slice(), &[0xff]] {
        assert!(matches!(
            permissions(Some(&then), text, NOW),
            Err(Unread::Then(_))
        ));
    }
}

/// A key revoked since is named, though the files of keys keep it revoked themselves, and where this
/// machine has no record each that still opens something is.
#[test]
fn a_key_revoked_since_is_named_before_the_yes() {
    let key = |name: &str, byte: u8| {
        let random = lemonfiber_fixtures::ports::Chance::exactly(Some(vec![byte; 32]));
        let secret = Secret::mint(&random);
        let secret = secret.unwrap_or_else(|| unreachable!("a source of randomness is there"));
        let made = (Scope::Read, Purpose::HomeAssistant);
        Record::minted(name, made.0, made.1, &secret, NOW, Minter::Operator)
    };
    let (stays, gone) = (key("stays", 1), key("gone", 2));
    let kept = |keys: Vec<Record>| serde_json::to_vec(&Kept { keys }).unwrap_or_default();
    let then = kept(vec![stays.clone(), gone.clone()]);
    let mut revoked = gone;
    revoked.revoked = Some(NOW);
    let now = kept(vec![stays, revoked]);

    let since = told(api_keys(Some(&now), &then, NOW));
    assert_eq!(names(&since), [("gone", Was::Removed)]);
    assert_eq!(since.without, None);
    assert_eq!(told(api_keys(Some(&then), &then, NOW)), Compared::default());
    let untold = told(api_keys(None, &then, NOW));
    assert_eq!(
        names(&untold),
        [("stays", Was::Untold), ("gone", Was::Untold)]
    );
    assert_eq!(told(api_keys(None, &now, NOW)).names.len(), 1);
}

/// An invitation is kept only as it stands today: one withdrawn, one made again since and one
/// that ran out by itself all go, and the last is not counted.
#[test]
fn an_invitation_that_does_not_stand_any_more_is_left_out_and_counted() {
    let offer = |offered: i64, lapses: i64| {
        let at = |seconds: i64| Instant::from_seconds(NOW.seconds().saturating_add_signed(seconds));
        serde_json::json!({ "offered": at(offered), "lapses": at(lapses) })
    };
    let then = bytes(&serde_json::json!({
        "stands": offer(-10, 60),
        "withdrawn": offer(-10, 60),
        "again": offer(-10, 60),
        "over": offer(-90, -60),
    }));
    let now = bytes(&serde_json::json!({
        "stands": offer(-10, 60),
        "again": offer(-5, 90),
        "since": offer(-1, 90),
    }));

    let compared = told(invitations(Some(&now), &then, NOW));

    assert_eq!(compared.unnamed, 2);
    let left: serde_json::Value =
        serde_json::from_slice(&compared.without.unwrap_or_default()).unwrap_or_default();
    let ids: Vec<&String> = left
        .as_object()
        .into_iter()
        .flat_map(|one| one.keys())
        .collect();
    assert_eq!(ids, ["stands"]);
    assert_eq!(
        told(invitations(Some(&then), &then, NOW)),
        Compared::default()
    );
    assert_eq!(told(invitations(None, &then, NOW)).unnamed, 3);
}

/// Every phone of `named`, each at its address.
fn phones(named: &[(&str, &str)]) -> Vec<u8> {
    let one = |(name, endpoint): &(&str, &str)| {
        serde_json::json!({
            "name": name, "endpoint": endpoint, "p256dh": "", "auth": "", "registered": NOW,
        })
    };
    let endpoints: Vec<_> = named.iter().map(one).collect();
    bytes(&serde_json::json!({ "endpoints": endpoints }))
}

#[test]
fn a_phone_removed_since_is_left_out_and_one_that_moved_keeps_the_address_of_today() {
    let then = phones(&[
        ("stays", "https://a"),
        ("gone", "https://b"),
        ("moved", "https://c"),
    ]);
    let now = phones(&[
        ("stays", "https://a"),
        ("moved", "https://d"),
        ("since", "https://e"),
    ]);

    let compared = told(endpoints(Some(&now), &then, NOW));

    assert_eq!(
        names(&compared),
        [("gone", Was::Removed), ("moved", Was::Changed)]
    );
    let left: push::Kept =
        serde_json::from_slice(&compared.without.unwrap_or_default()).unwrap_or_default();
    let left: Vec<(&str, &str)> = left
        .endpoints
        .iter()
        .map(|one| (one.name.as_str(), one.endpoint.as_str()))
        .collect();
    assert_eq!(left, [("stays", "https://a"), ("moved", "https://d")]);
    assert_eq!(
        told(endpoints(Some(&then), &then, NOW)),
        Compared::default()
    );
    assert_eq!(told(endpoints(None, &then, NOW)).names.len(), 3);
}

/// Every notification service of `named`, with who receives on it.
fn services(named: &[(&str, &[&str])]) -> Vec<u8> {
    let one = |(id, receivers): &(&str, &[&str])| {
        serde_json::json!({
            "id": id, "kind": "ntfy", "url": "https://ntfy", "chosen_by": "operator",
            "receivers": receivers, "attempts": 5, "delays": [1], "proof": "unproven", "added": 1,
        })
    };
    let backends: Vec<_> = named.iter().map(one).collect();
    bytes(&serde_json::json!({ "backends": backends }))
}

#[test]
fn a_member_who_stopped_receiving_does_not_receive_again() {
    let then = services(&[("house", &["anna", "ben"]), ("old", &["cas"])]);
    let now = services(&[("house", &["anna", "dirk"])]);

    let compared = told(receivers(Some(&now), &then, NOW));

    assert_eq!(compared.unnamed, 1);
    let left: backends::Kept =
        serde_json::from_slice(&compared.without.unwrap_or_default()).unwrap_or_default();
    let left: Vec<(&str, Vec<String>)> = left
        .backends
        .iter()
        .map(|one| (one.id.as_str(), one.receivers.clone()))
        .collect();
    assert_eq!(
        left,
        [
            ("house", vec!["anna".to_owned()]),
            ("old", vec!["cas".to_owned()])
        ]
    );
    assert_eq!(
        told(receivers(Some(&then), &then, NOW)),
        Compared::default()
    );
    assert_eq!(told(receivers(None, &then, NOW)).unnamed, 3);
}

#[test]
fn a_record_that_does_not_read_is_no_empty_one() {
    for compare in [invitations, endpoints, receivers, api_keys] {
        assert!(matches!(
            compare(Some(b"["), b"{}", NOW),
            Err(Unread::Now(_))
        ));
        assert!(matches!(
            compare(Some(b"{}"), b"[", NOW),
            Err(Unread::Then(_))
        ));
    }
}

/// A credential of a service taken from a plugin since is named as it is approved, with no service
/// beside it.
#[test]
fn a_credential_taken_from_a_plugin_since_is_named_as_it_is_approved() {
    let grant = Grant {
        credential: "SONARR_API_KEY".to_owned(),
        owner: Owner::Service("sonarr".to_owned()),
        serves: "library.curate".to_owned(),
        asks: Some(RENDERER_ADAPTER.to_owned()),
        at: Some(NOW),
    };
    let name = grant.approval(RENDERER);
    let then = register(vec![Installed {
        granted: vec![grant],
        ..a_renderer()
    }]);

    let compared = told(permissions(Some(&register(vec![a_renderer()])), &then, NOW));

    assert_eq!(names(&compared), [(name.as_str(), Was::Removed)]);
}
