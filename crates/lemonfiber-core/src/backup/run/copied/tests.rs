/// What a copy that was cut off left waiting goes, and nothing else beside it does.
#[test]
fn what_a_copy_that_was_cut_off_left_waiting_goes() {
    let dir = lemonfiber_fixtures::scratch::Scratch::named("backup-spooled");
    for name in ["one.tar.gz.spool", "theirs"] {
        assert!(std::fs::create_dir_all(dir.join(name).join("within")).is_ok());
    }

    super::swept(&dir);

    assert!(!dir.join("one.tar.gz.spool").exists() && dir.join("theirs").exists());
}
