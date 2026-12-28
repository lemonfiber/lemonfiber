use super::{merged, Before};

/// `held`, before an install writing `wrote`.
fn before(wrote: &[&str], held: &str) -> Before {
    Before {
        wrote: wrote.iter().map(|&name| name.to_owned()).collect(),
        held: held.to_owned(),
    }
}

#[test]
fn a_file_the_install_wrote_whole_returns_to_every_line_it_held() {
    for held in [
        "# the stack's\nKEY=\"old\"\nTZ=UTC\n",
        "KEY=old",
        "\nTZ=UTC\n\n",
        "",
    ] {
        assert_eq!(
            merged(&before(&["KEY", "NEW"], held), "KEY=n\nNEW=n\n"),
            held
        );
    }
}

#[test]
fn a_line_somebody_wrote_since_is_kept_and_none_the_install_wrote_is() {
    let kept = before(&["KEY", "NEW"], "KEY=old\nTZ=UTC\nLANG=en\n");

    assert_eq!(
        merged(&kept, "KEY=n\nNEW=n\nTZ=CET\nADDED=1\n"),
        "KEY=old\nTZ=CET\nLANG=en\nADDED=1\n"
    );
}
