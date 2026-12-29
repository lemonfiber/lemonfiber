use super::{in_the_way, refusing, Barred, Found};

/// A media server whose data was `found` in a directory of its own under `name`.
fn barred(name: &str, found: Found) -> (Barred, lemonfiber_fixtures::scratch::Scratch) {
    let at = lemonfiber_fixtures::scratch::Scratch::new(name);
    let barred = Barred {
        plugin: "komga".to_owned(),
        service: "komga".to_owned(),
        name: "Komga".to_owned(),
        found,
        oldest: "12".to_owned(),
        ours: false,
        directory: at.join("komga"),
    };
    (barred, at)
}

/// **What stands in the way says both ways on**: with the data, and without it, as commands
/// that can be run in turn, the directory going to a name that is not there yet.
#[test]
fn what_stands_in_the_way_says_how_to_go_on_with_the_data_and_without_it() {
    let (one, at) = barred("dating-steps", Found::Wrote("10.11.11".to_owned()));
    assert!(std::fs::create_dir_all(at.join("komga.before")).is_ok());

    let said = in_the_way(&one);

    assert_eq!(said.found.as_deref(), Some("10.11.11"));
    assert_eq!(said.unknown, None);
    assert_eq!(said.directory, at.join("komga").display().to_string());
    assert!(
        said.keeping
            .as_ref()
            .is_some_and(|way| way.contains("12 or later")),
        "{said:?}"
    );
    assert!(said.lost.contains("what was watched"), "{said:?}");
    let commands: Vec<String> = said.steps.iter().map(|one| one.command.join(" ")).collect();
    assert_eq!(
        commands,
        vec![
            "lemonfiber plugin remove komga".to_owned(),
            format!(
                "mv {} {}",
                at.join("komga").display(),
                at.join("komga.before-2").display()
            ),
        ]
    );
    let moves = said.steps.iter().find_map(|one| one.moves.as_ref());
    assert_eq!(
        moves.map(|one| one.to.clone()),
        Some(at.join("komga.before-2").display().to_string())
    );
}

/// **Data lemonfiber's own service wrote has no way on, and the refusal says so**, with what
/// starts afresh and what stays; one whose version is not known is asked for it first.
#[test]
fn data_of_a_service_lemonfiber_ran_is_said_not_to_be_taken_over() {
    let (mut one, _at) = barred("dating-ours", Found::Wrote("10.11.11".to_owned()));
    one.ours = true;

    assert_eq!(in_the_way(&one).keeping, None);
    assert_eq!(in_the_way(&one).steps.len(), 2);
    let refusal = refusing::refused(std::slice::from_ref(&one));
    let meaning = refusal.map(|one| one.meaning).unwrap_or_default();
    assert!(meaning.contains("cannot take that data over"), "{meaning}");
    assert!(meaning.contains("never deletes it"), "{meaning}");
    assert!(!meaning.contains("12 or later"), "{meaning}");

    one.found = Found::Unsaid;
    assert!(in_the_way(&one)
        .keeping
        .is_some_and(|way| way.contains("start Komga as it is now")));
}

/// A refusal names every service in the way and each reason, and one over nothing is none.
#[test]
fn a_refusal_names_every_service_in_the_way() {
    let (older, _at) = barred("dating-older", Found::Wrote("10.11.11".to_owned()));
    let (contradicted, _at) = barred(
        "dating-contradicted",
        Found::Contradicted {
            noted: "10.11.11".to_owned(),
            standing: "12.4".to_owned(),
        },
    );
    let (unsaid, _at) = barred("dating-unsaid", Found::Unsaid);
    assert!(in_the_way(&unsaid).unknown.is_some());

    let refusal = refusing::refused(&[older, contradicted, unsaid]);

    let refusal = refusal.unwrap_or_else(|| unreachable!("three services stand in the way"));
    assert_eq!(refusal.code.as_str(), "PLUGIN-61");
    for word in [
        "of version 10.11.11",
        "from 12 on",
        "of 12.4 by the container",
        "cannot be told",
    ] {
        assert!(
            refusal.summary.contains(word),
            "{word}: {}",
            refusal.summary
        );
    }
    assert!(refusing::refused(&[]).is_none());
}
