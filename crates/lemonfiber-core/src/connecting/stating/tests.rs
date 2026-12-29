use lemonfiber_manifest::container::ToldAt;
use serde_json::json;

use super::{stated, Stated, Unstated, LONGEST_ID, LONGEST_NAME, LONGEST_RELEASE};

fn told() -> ToldAt {
    ToldAt {
        path: "/about".to_owned(),
        id: "/id".to_owned(),
        version: "/release/number".to_owned(),
        name: "/name".to_owned(),
    }
}

fn read(id: &str, version: &str, name: &str) -> Result<Stated, Unstated> {
    let answer = json!({
        "id": id,
        "release": { "number": version },
        "name": name,
        "owner": "nobody asked",
    });
    stated(answer.to_string().as_bytes(), &told())
}

#[test]
fn the_three_parts_are_read_where_the_manifest_says_and_nothing_else_is() {
    let read = read("4815162342", "10.11.11", "Living room");
    assert_eq!(
        read,
        Ok(Stated {
            id: "4815162342".to_owned(),
            version: "10.11.11".to_owned(),
            name: "Living room".to_owned(),
        })
    );
    assert!(!format!("{read:?}").contains("nobody asked"));
}

#[test]
fn a_release_and_a_name_are_cut_and_nothing_in_them_moves_a_cursor() {
    let long = "a".repeat(LONGEST_NAME + LONGEST_RELEASE);
    let cut = read("1", &long, &long);
    assert_eq!(
        cut.map(|one| (one.version.len(), one.name.len())),
        Ok((LONGEST_RELEASE, LONGEST_NAME))
    );
    let laid_out = read("1", "12.4\u{1b}[2J", "Living\u{202e}room\n");
    assert_eq!(
        laid_out.map(|one| (one.version, one.name)),
        Ok((
            "12.4\\1b[2J".to_owned(),
            "Living\\e2\\80\\aeroom\\0a".to_owned()
        ))
    );
}

#[test]
fn an_id_that_could_not_tell_two_servers_apart_is_none() {
    let longest = "a".repeat(LONGEST_ID);
    assert!(read(&longest, "12.4", "Films").is_ok());
    for id in ["", "  ", &format!("{longest}a"), "48\u{200b}15"] {
        assert_eq!(read(id, "12.4", "Films"), Err(Unstated::NoId), "{id:?}");
    }
}

#[test]
fn an_answer_holding_less_says_what_it_does_not_hold() {
    assert_eq!(stated(b"<html>", &told()), Err(Unstated::NotJson));
    assert_eq!(stated(b"[]", &told()), Err(Unstated::NoId));
    assert_eq!(stated(br#"{"id":7}"#, &told()), Err(Unstated::NoId));
    assert_eq!(read("1", "", "Films"), Err(Unstated::NoRelease));
    assert_eq!(read("1", "12.4", " "), Err(Unstated::NoName));
}
