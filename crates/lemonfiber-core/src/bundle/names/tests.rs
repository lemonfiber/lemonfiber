use super::{Kind, Names};
use crate::bundle::Filenames;

/// The names among `values`, over a stack running one service called Sonar Tower.
fn names(values: &[(Kind, &str)]) -> Names {
    let values: Vec<(Kind, String)> = values
        .iter()
        .map(|(kind, value)| (*kind, (*value).to_owned()))
        .collect();
    Names::of(&values, &["Sonartower".to_owned()])
}

/// What `text` reads as with `values` replaced.
fn said(values: &[(Kind, &str)], text: &str) -> String {
    names(values).replaced(text, Filenames::Replaced)
}

/// Each `text` with `values` replaced reads as what stands beside it.
fn read_as(values: &[(Kind, &str)], pairs: &[(&str, &str)]) {
    for (text, read) in pairs {
        assert_eq!(said(values, text), *read, "{text}");
    }
}

/// Every one of `texts` reads as it was written.
fn untouched(values: &[(Kind, &str)], texts: &[&str]) {
    for text in texts {
        assert_eq!(said(values, text), *text);
    }
}

#[test]
fn one_title_in_every_spelling_has_one_number() {
    assert_eq!(
        said(
            &[(Kind::Title, "The Matrix"), (Kind::Title, "the matrix")],
            "The Matrix | the.matrix.1999.1080p-GRP | THE_MATRIX | The%20Matrix | The - Matrix"
        ),
        "<title-1> | <title-1>.1999.1080p-GRP | <title-1> | <title-1> | <title-1>"
    );
}

#[test]
fn values_are_numbered_by_kind_in_the_order_they_are_met_and_keep_their_number() {
    let names = names(&[
        (Kind::Member, "Anna"),
        (Kind::Member, "Bert"),
        (Kind::Device, "Annas tablet"),
    ]);
    assert_eq!(
        names.replaced("Bert, then ANNA, then bert", Filenames::Replaced),
        "<member-1>, then <member-2>, then <member-1>"
    );
    assert_eq!(
        names.replaced("anna on Annas tablet", Filenames::Replaced),
        "<member-2> on <device-1>"
    );
}

#[test]
fn a_name_that_is_an_ordinary_word_stays_in_an_ordinary_sentence() {
    let house = [
        (Kind::Member, "Will"),
        (Kind::Title, "Lost"),
        (Kind::Device, "Home"),
        (Kind::Title, "The Good Place"),
        (Kind::Title, "1917"),
        (Kind::Member, "Al"),
        (Kind::Device, "Sonartower"),
    ];
    untouched(
        &house,
        &[
            "the connection will be lost",
            "Will retry: connection lost 2024-01-02 10:00:00",
            "lost 2024/01/02",
            "the user will be asked at home",
            "keep the good place open",
            "listening on port 1917",
            "version 19.1.7",
            "al fresco",
            "sonartower started",
            "lost s",
            "lost axb",
        ],
    );
}

#[test]
fn a_name_that_is_an_ordinary_word_is_replaced_where_the_text_shows_it_is_a_name() {
    read_as(
        &[
            (Kind::Member, "Will"),
            (Kind::Title, "Lost"),
            (Kind::Title, "The Good Place"),
            (Kind::Title, "1917"),
            (Kind::Member, "Al"),
        ],
        &[
            (r#"signed in "will""#, r#"signed in "<member-1>""#),
            (r#"{\"by\":\"Al\"}"#, r#"{\"by\":\"<member-1>\"}"#),
            ("[Will] signed in", "[<member-1>] signed in"),
            ("user=will ok", "user=<member-1> ok"),
            (
                r#""userName": will signed in"#,
                r#""userName": <member-1> signed in"#,
            ),
            ("User Will signed in", "User <member-1> signed in"),
            ("Lost.S01E02.1080p", "<title-1>.S01E02.1080p"),
            ("lost s1", "<title-1> s1"),
            ("Lost 1x02", "<title-1> 1x02"),
            ("Lost season 2", "<title-1> season 2"),
            ("Lost (2004) found", "<title-1> (2004) found"),
            ("1917.2019.1080p", "<title-1>.2019.1080p"),
            ("started The Good Place now", "started <title-1> now"),
            ("the.good.place.mux", "<title-1>.mux"),
        ],
    );
}

#[test]
fn the_longest_value_is_taken_and_a_longer_word_is_another_word() {
    read_as(
        &[
            (Kind::Title, "The Matrix"),
            (Kind::Title, "The Matrix Reloaded"),
            (Kind::Member, "Anna"),
        ],
        &[
            ("The Matrix Reloaded, The Matrix", "<title-1>, <title-2>"),
            (
                "Annabel banana joanna anna-laptop Anna's anna_x",
                "Annabel banana joanna <member-1>-laptop <member-1>'s <member-1>_x",
            ),
            ("The | Matrix", "The | Matrix"),
            ("The    Matrix", "The    Matrix"),
        ],
    );
}

#[test]
fn what_is_two_kinds_is_the_first_of_them() {
    assert_eq!(
        said(
            &[(Kind::Title, "Amelia"), (Kind::Member, "Amelia")],
            "amelia"
        ),
        "<member-1>"
    );
}

#[test]
fn accents_apostrophes_and_an_ampersand_are_spelled_more_than_one_way() {
    read_as(
        &[
            (Kind::Title, "Amélie"),
            (Kind::Title, "Schitt's Creek"),
            (Kind::Title, "Fleur & Rex"),
            (Kind::Title, "Straße"),
            (Kind::Title, "Сталкер"),
        ],
        &[
            (
                "Amelie AMÉLIE Am%C3%A9lie Ame\u{301}lie",
                "<title-1> <title-1> <title-1> <title-1>",
            ),
            (
                "Schitts.Creek and Schitt's Creek",
                "<title-1> and <title-1>",
            ),
            ("Fleur.and.Rex", "<title-1>"),
            ("strasse", "<title-1>"),
            ("СТАЛКЕР", "<title-1>"),
        ],
    );
}

#[test]
fn a_name_in_a_script_without_spaces_is_found_inside_a_run_of_it_from_two_characters() {
    let house = [
        (Kind::Title, "東京"),
        (Kind::Title, "トトロ"),
        (Kind::Title, "기생충"),
        (Kind::Title, "千と千尋の神隠し"),
        (Kind::Title, "光"),
    ];
    read_as(
        &house,
        &[
            ("正在播放東京 1080p", "正在播放<title-1> 1080p"),
            ("となりのトトロを再生", "となりの<title-1>を再生"),
            ("기생충을 재생", "<title-1>을 재생"),
            ("千と千尋の神隠し.mux", "<title-1>.mux"),
            ("%E6%9D%B1%E4%BA%AC", "<title-1>"),
            ("「光」", "「<title-1>」"),
        ],
    );
    untouched(&house, &["光線", "東の京"]);
}

#[test]
fn an_address_is_replaced_only_as_it_is_written() {
    read_as(
        &[
            (Kind::Address, "192.168.1.10"),
            (Kind::Address, "fe80::1"),
            (Kind::Address, "home.example"),
            (Kind::Address, "nas"),
        ],
        &[
            (
                "http://192.168.1.10:8989/x 192.168.1.101 192-168-1-10",
                "http://<address-1>:8989/x 192.168.1.101 192-168-1-10",
            ),
            ("[fe80::1]", "[<address-1>]"),
            (
                "tv.HOME.example home example",
                "tv.<address-1> home example",
            ),
            ("nas full", "nas full"),
            (
                "http://nas/x root@nas nas:8080",
                "http://<address-1>/x root@<address-1> <address-1>:8080",
            ),
        ],
    );
}

#[test]
fn a_title_stays_whole_where_filenames_are_shown() {
    let names = names(&[(Kind::Member, "Anna"), (Kind::Title, "Anna Karenina")]);
    assert_eq!(
        names.replaced("Anna played Anna Karenina", Filenames::Shown),
        "<member-1> played Anna Karenina"
    );
}

#[test]
fn a_text_is_as_it_was_where_nothing_is_known_or_an_escape_is_none() {
    assert_eq!(
        Names::default().replaced("Anna", Filenames::Replaced),
        "Anna"
    );
    untouched(
        &[(Kind::Member, "Anna"), (Kind::Member, " ")],
        &["100% %zz %ff %E5%85 %F0%A0%80%80", ""],
    );
}
