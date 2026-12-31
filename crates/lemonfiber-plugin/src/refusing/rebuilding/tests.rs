use crate::refusing::tests::siblings::{refused_at, running};

#[test]
fn a_guard_told_of_keys_names_the_file_it_keeps_what_it_enforces_in() {
    for (speaks, rebuilt, refused) in [
        ("stream.guard@1.1", "", true),
        (
            "stream.guard@1.1",
            "rebuilt = [\"state/guard.json\"]\n",
            false,
        ),
        ("stream.guard@1", "", false),
        ("media.serve@1.1", "", false),
    ] {
        let said = running(&format!("speaks = [\"{speaks}\"]\n{rebuilt}"), &[]);
        let found = refused_at(&said, "komga", "rebuilt");
        assert_eq!(found.len(), usize::from(refused), "{speaks}: {said:?}");
        assert!(
            found.iter().all(|one| one.contains("stream.guard@1.1")
                && one.contains("a restore would bring back")),
            "{found:?}"
        );
    }
}
