use super::{running, standing, Crossing, Release, Standing};

/// The release `called` of a service that `plugin` at `version` brought.
fn release(called: &str, plugin: Option<&str>, version: Option<&str>) -> Release {
    Release {
        service: "jellyfin".to_owned(),
        called: called.to_owned(),
        digest: Some(format!("sha256:{called}")),
        plugin: plugin.map(str::to_owned),
        version: version.map(str::to_owned),
    }
}

/// How files of `was` stand to `now`.
fn crosses(was: Option<&str>, now: Option<&str>, is_older: bool) -> Standing<'static> {
    Standing::Crosses(Crossing {
        was: was.map(str::to_owned),
        now: now.map(str::to_owned),
        is_older,
    })
}

#[test]
fn files_of_a_later_release_are_told_from_those_of_an_earlier_one_and_of_the_same() {
    let ten = [release("10.11.11", Some("jellyfin"), Some("1.4.0"))];
    let twelve = [release("12.4", Some("jellyfin"), Some("2.0.0"))];

    assert_eq!(standing("jellyfin", &ten, &ten), Standing::Same);
    assert_eq!(
        standing("jellyfin", &ten, &twelve),
        crosses(Some("10.11.11"), Some("12.4"), true)
    );
    let [was] = &twelve;
    let [now] = &ten;
    assert_eq!(
        standing("jellyfin", &twelve, &ten),
        Standing::Newer(was, now)
    );
}

/// A plugin whose version moved and whose service did not wrote nothing another release reads.
#[test]
fn a_later_plugin_that_runs_the_same_image_is_the_same_release() {
    let was = [release("12.4", Some("jellyfin"), Some("2.1.0"))];
    let now = [release("12.4", Some("jellyfin"), Some("2.0.0"))];

    assert_eq!(standing("jellyfin", &was, &now), Standing::Same);
}

#[test]
fn what_cannot_be_ordered_is_said_to_be_unknown_and_never_guessed() {
    let ours = release("one", Some("jellyfin"), Some("1.0.0"));
    let another = release("two", Some("another"), Some("2.0.0"));
    let own = release("three", None, None);
    let odd = release("four", Some("jellyfin"), Some("not a version"));

    for other in [another, own, odd] {
        assert_eq!(
            standing("jellyfin", std::slice::from_ref(&other), &[ours.clone()]),
            crosses(Some(&other.called), Some("one"), false)
        );
    }
    assert_eq!(
        standing("jellyfin", &[], &[ours.clone()]),
        crosses(None, Some("one"), false)
    );
    assert_eq!(
        standing("jellyfin", &[ours], &[]),
        crosses(Some("one"), None, false)
    );
}

/// The stack's own services and an installed plugin's are each noted with what brought them,
/// and a stack of the operator's own with no version, since nothing orders its releases.
#[test]
fn every_service_this_machine_runs_is_noted_with_what_brought_it() {
    let scratch = lemonfiber_fixtures::scratch::Scratch::new("releases-running");
    let mut ctx = crate::test_support::a_context()
        .over(crate::test_support::embedded())
        .build();
    ctx.settings.env_file = Some(scratch.path().join(".env"));
    let placed = crate::test_support::a_placed("komga", &[], None);
    let mut register = crate::plugin::Register::empty();
    let brought = crate::test_support::an_installed("shelving", vec![placed]);
    let version = brought.version.clone();
    assert!(register.record(brought).is_ok());
    let kept = crate::app::plugins::kept_at(&ctx).unwrap_or_default();
    assert!(std::fs::write(kept, register.to_json().unwrap_or_default()).is_ok());

    let noted = running(&ctx);
    let of = |service: &str| noted.iter().find(|one| one.service == service).cloned();

    assert_eq!(
        of("komga").map(|one| (one.plugin, one.version)),
        Some((Some("shelving".to_owned()), Some(version)))
    );
    let own = noted.iter().find(|one| one.plugin.is_none());
    assert_eq!(
        own.and_then(|one| one.version.as_deref()),
        Some(env!("CARGO_PKG_VERSION"))
    );
}
