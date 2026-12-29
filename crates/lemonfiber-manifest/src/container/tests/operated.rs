//! What a service takes of the operator's own: the releases it is connected at, and where
//! such a server says who it is.

use super::super::{Own, Taken, ToldAt};
use super::{plain, wrong, NONE};

fn own(from: &str, majors: &[u32]) -> Own {
    Own {
        from: from.to_owned(),
        majors: majors.to_vec(),
        told_at: ToldAt {
            path: "/about".to_owned(),
            id: "/id".to_owned(),
            version: "/release/number".to_owned(),
            name: "/name".to_owned(),
        },
    }
}

fn refused(own: &Own) -> Vec<String> {
    let none = NONE;
    let mut one = plain(&none);
    one.own = Some(own);
    wrong(&one)
}

#[test]
fn a_release_is_taken_from_the_oldest_on_in_the_majors_proved() {
    let own = own("10.11", &[10, 12]);
    for (version, taken) in [
        ("10.11", Taken::Yes),
        ("10.11.0", Taken::Yes),
        ("10.11.11", Taken::Yes),
        ("10.12", Taken::Yes),
        ("12.4", Taken::Yes),
        ("12.4-rc1", Taken::Yes),
        ("10.10.7", Taken::Older),
        ("10.9", Taken::Older),
        ("9.99", Taken::Older),
        ("11.0", Taken::Unproven),
        ("13.0", Taken::Unproven),
        ("nightly", Taken::Unproven),
        ("", Taken::Unproven),
    ] {
        assert_eq!(own.takes(version), taken, "{version:?}");
    }
}

#[test]
fn a_table_naming_a_release_a_path_and_each_part_is_taken() {
    assert_eq!(refused(&own("10.11", &[10, 12])), Vec::<String>::new());
}

#[test]
fn a_release_that_is_none_and_a_major_left_out_are_each_refused_where_they_are() {
    for from in ["10.x", "", "10.11-rc1"] {
        assert_eq!(
            refused(&own(from, &[10])),
            [format!(
                "service jellyfin.own.from: {from} is no release: it is numbers separated by a dot"
            )]
        );
    }
    for majors in [&[][..], &[12]] {
        assert_eq!(
            refused(&own("10.11", majors)),
            ["service jellyfin.own.majors: does not name the major of 10.11, the oldest release"]
        );
    }
}

#[test]
fn a_path_or_a_pointer_that_names_nothing_is_refused_where_it_is() {
    for path in ["about", "/a b", "/about?full=1", "/about#top"] {
        let mut own = own("10.11", &[10]);
        own.told_at.path = path.to_owned();
        assert_eq!(
            refused(&own),
            [format!(
                "service jellyfin.own.told_at.path: {path} is no path: it starts with / and \
                 holds no space, ? or #"
            )]
        );
    }
    let mut unpointed = own("10.11", &[10]);
    unpointed.told_at.id = "id".to_owned();
    unpointed.told_at.version = "/".to_owned();
    unpointed.told_at.name = String::new();
    assert_eq!(
        refused(&unpointed),
        [
            "service jellyfin.own.told_at.id: id is no JSON pointer to a part of the answer",
            "service jellyfin.own.told_at.version: / is no JSON pointer to a part of the answer",
            "service jellyfin.own.told_at.name:  is no JSON pointer to a part of the answer",
        ]
    );
}
