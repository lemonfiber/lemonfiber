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

/// A household as every way of writing it below is held against.
const HOUSE: [(Kind, &str); 5] = [
    (Kind::Member, "Anna"),
    (Kind::Member, "Amélie"),
    (Kind::Member, "Sam"),
    (Kind::Title, "The Matrix"),
    (Kind::Address, "nas.example"),
];

#[test]
fn what_stands_against_a_colour_is_found() {
    read_as(
        &HOUSE,
        &[
            (
                "\u{1b}[32mAnna\u{1b}[0m left",
                "\u{1b}[32m<member-1>\u{1b}[0m left",
            ),
            ("\u{1b}[38;5;12mThe Matrix", "\u{1b}[38;5;12m<title-1>"),
            ("The\u{1b}[0m \u{1b}[1mMatrix is held", "<title-1> is held"),
            ("INF\u{1b}[0mnas.example", "INF\u{1b}[0m<address-1>"),
            ("\u{9b}1mAnna", "\u{9b}1m<member-1>"),
            (
                "user=\u{1b}[36mSam\u{1b}[0m",
                "user=\u{1b}[36m<member-1>\u{1b}[0m",
            ),
            (
                "\\u001b[32mAnna\\u001b[0m",
                "\\u001b[32m<member-1>\\u001b[0m",
            ),
            (
                "\\x1b[32mAnna and \\033[1mAnna",
                "\\x1b[32m<member-1> and \\033[1m<member-1>",
            ),
            ("\\e[32mAnna", "\\e[32m<member-1>"),
            ("An\u{1b}[7mna\u{1b}[0m", "<member-1>\u{1b}[0m"),
        ],
    );
}

#[test]
fn what_stands_against_an_escape_of_a_quoted_text_is_found() {
    read_as(
        &HOUSE,
        &[
            (
                r#"{"said":"line\nAnna left"}"#,
                r#"{"said":"line\n<member-1> left"}"#,
            ),
            (
                r"tab\tThe Matrix\r\nnas.example",
                r"tab\t<title-1>\r\n<address-1>",
            ),
            (r"twice\\nAnna", r"twice\\n<member-1>"),
            (r#"{\"user\":\"Sam\"}"#, r#"{\"user\":\"<member-1>\"}"#),
            (r"user=\u0022Sam\u0022", r"user=\u0022<member-1>\u0022"),
        ],
    );
}

#[test]
fn a_letter_written_as_its_number_is_that_letter() {
    read_as(
        &HOUSE,
        &[
            (r"Am\u00e9lie left", "<member-1> left"),
            (r"Am\u00E9lie and Am\\u00e9lie", "<member-1> and <member-1>"),
            (
                r"Am\u{e9}lie, Am\xe9lie, \u0041nna",
                "<member-1>, <member-1>, <member-2>",
            ),
            (
                r"The\u0020Matrix on nas\u002eexample",
                "<title-1> on <address-1>",
            ),
        ],
    );
    read_as(
        &[(Kind::Title, "𠮷野家の夏")],
        &[(r"saw \ud842\udfb7野家の夏", "saw <title-1>")],
    );
}

#[test]
fn a_backslash_of_a_path_is_no_escape() {
    read_as(
        &[(Kind::Member, "Nanna"), (Kind::Member, "Ursula")],
        &[(
            r"C:\Users\nanna and C:\Users\ursula",
            r"C:\Users\<member-1> and C:\Users\<member-2>",
        )],
    );
}

#[test]
fn an_escape_that_names_nothing_stays_and_breaks_nothing() {
    untouched(
        &HOUSE,
        &[
            r"\u12",
            r"\ud842 \ud842\u0041",
            r"\u{zz} \u{110000}",
            r"\",
            r"\\",
            r"\q",
            "\u{1b}",
            "\u{1b}[",
            "\u{1b}[31",
        ],
    );
}

#[test]
fn whose_home_it_is_is_replaced_in_a_path_even_where_it_is_an_ordinary_word() {
    read_as(
        &[(Kind::Member, "sam"), (Kind::Member, "user")],
        &[
            ("/home/sam/media", "/home/<member-1>/media"),
            (r"C:\Users\user\media", r"C:\Users\<member-1>\media"),
            (
                r#"{"at":"C:\\Users\\sam"}"#,
                r#"{"at":"C:\\Users\\<member-1>"}"#,
            ),
            ("/Users/sam", "/Users/<member-1>"),
        ],
    );
    untouched(
        &[(Kind::Member, "sam"), (Kind::Device, "user")],
        &["at home sam", "/srv/sam", "/home/user"],
    );
}

#[test]
fn a_home_is_whoever_the_directory_after_it_is_called_for() {
    for (place, whose) in [
        ("/home/anna/media", Some("anna")),
        (r"C:\Users\Anna\AppData", Some("Anna")),
        ("/mnt/c/Users/anna", Some("anna")),
        ("/var/home/anna", Some("anna")),
        ("/home", None),
        ("/home/", None),
        ("/srv/media", None),
    ] {
        assert_eq!(super::housed(place).as_deref(), whose, "{place}");
    }
}

/// Each of `names` is found where a text holds it exactly as it is known: alone, between
/// quotes, and in a sentence.
fn found_as_known(kind: Kind, names: &[&str]) {
    for name in names {
        let stood = format!("<{}-1>", kind.word());
        for (before, after) in [("", ""), ("\"", "\""), ("signed in: ", " from here")] {
            assert_eq!(
                said(&[(kind, name)], &format!("{before}{name}{after}")),
                format!("{before}{stood}{after}"),
                "{name}"
            );
        }
    }
}

#[test]
fn a_member_known_by_an_address_or_a_login_is_found_as_it_is_known() {
    found_as_known(
        Kind::Member,
        &[
            "anna@example.com",
            "anna+tv@example.com",
            r"ANNA\bert",
            r"HUIS\nick",
            "anna#1",
            "tom#1",
            "will@home.com",
            "~al~",
        ],
    );
    read_as(
        &[
            (Kind::Member, "anna@example.com"),
            (Kind::Member, r"ANNA\bert"),
            (Kind::Member, "Anna"),
        ],
        &[
            ("user=ANNA%40Example.com ok", "user=<member-1> ok"),
            (r#"{"by":"ANNA\\bert"}"#, r#"{"by":"<member-1>"}"#),
            (r"ANNA\bert and anna", "<member-1> and <member-2>"),
        ],
    );
}

#[test]
fn a_name_whose_letters_are_joined_by_what_is_not_seen_is_found_as_it_is_known() {
    found_as_known(
        Kind::Member,
        &[
            "विष्णु",
            "राजेन्द्र",
            "কৃষ্ণা",
            "கார்த்திக்",
            "علی\u{200c}رضا",
            "ක්\u{200d}රිෂ්ණ",
            "An\u{ad}na",
            "مُحَمَّد",
        ],
    );
    read_as(
        &[(Kind::Member, "علی\u{200c}رضا"), (Kind::Member, "مُحَمَّد")],
        &[
            ("علی رضا", "<member-1>"),
            ("علیرضا", "<member-1>"),
            ("محمد", "<member-1>"),
        ],
    );
}

#[test]
fn a_name_holding_a_picture_or_a_sign_is_found_as_it_is_known() {
    found_as_known(
        Kind::Device,
        &[
            "Anna ❤ Bert",
            "Anna ❤️❤️❤️ Bert",
            "Tom 🦄",
            "👩‍👧 Anna",
            "🦄",
            "👩‍👧",
        ],
    );
    found_as_known(
        Kind::Title,
        &["A$AP Rocky", "Ke$ha", "WALL·E", "M*A*S*H", "N.W.A."],
    );
    read_as(
        &[(Kind::Device, "Anna ❤ Bert"), (Kind::Device, "🦄")],
        &[
            ("anna bert", "<device-1>"),
            (r"on \ud83e\udd84 now", "on <device-1> now"),
            ("on %F0%9F%A6%84 now", "on <device-1> now"),
            ("on 🐴 now", "on 🐴 now"),
        ],
    );
}

#[test]
fn a_title_joined_by_a_dash_or_a_long_row_of_signs_is_found_as_it_is_known() {
    found_as_known(
        Kind::Title,
        &[
            "Mission: Impossible – Fallout",
            "Harry Potter — Part 1",
            "Once Upon a Time... in Hollywood",
            "Tick, Tick... Boom!",
            "Kill Bill >>>> Volume",
        ],
    );
    read_as(
        &[
            (Kind::Title, "Mission: Impossible - Fallout"),
            (Kind::Title, "Once Upon a Time... in Hollywood"),
        ],
        &[
            ("Mission Impossible – Fallout", "<title-1>"),
            ("once.upon.a.time.in.hollywood", "<title-1>"),
        ],
    );
    untouched(
        &[(Kind::Title, "The >>>> Matrix")],
        &["The >>\n>> Matrix", "The >> Matrix", "The │ Matrix"],
    );
}

#[test]
fn a_value_of_common_signs_alone_is_replaced_only_where_the_text_shows_it_is_a_name() {
    let house = [
        (Kind::Title, "!!!"),
        (Kind::Device, "…"),
        (Kind::Member, "\u{200d}"),
    ];
    read_as(
        &house,
        &[("album: !!! and '…'", "album: <title-1> and '<device-1>'")],
    );
    untouched(&house, &["failed!!! waiting…", "!!", "a\u{200d}b"]);
}

#[test]
fn a_title_of_ordinary_words_is_found_as_it_is_written() {
    read_as(
        &[
            (Kind::Title, "(500) Days of Summer"),
            (Kind::Title, "Good Night, and Good Luck."),
            (Kind::Title, "Face/Off"),
            (Kind::Title, "9-1-1"),
        ],
        &[
            ("played (500) Days of Summer now", "played <title-1> now"),
            ("played 500 Days of Summer now", "played <title-1> now"),
            ("Good Night, and Good Luck.", "<title-1>"),
            ("Good Night, and Good Luck was held", "<title-1> was held"),
            ("Face/Off is there", "<title-1> is there"),
            ("GOOD night and good luck", "GOOD night and good luck"),
            ("saw 9-1-1 today", "saw <title-1> today"),
        ],
    );
    untouched(
        &[(Kind::Title, "Face/Off"), (Kind::Title, "9-1-1")],
        &["face off", "version 9.1.1"],
    );
}

#[test]
fn an_address_and_a_title_of_the_same_words_are_both_found() {
    read_as(
        &[
            (Kind::Address, "the-office"),
            (Kind::Title, "The Office"),
            (Kind::Title, "Mad Men"),
        ],
        &[(
            "http://the-office/x plays The Office, Mad Men, on the-office",
            "http://<address-1>/x plays <title-1>, <title-2>, on <address-1>",
        )],
    );
}

#[test]
fn a_letter_built_up_of_others_is_the_letter_it_builds() {
    read_as(
        &[
            (Kind::Member, "Nguyễn"),
            (Kind::Title, "がっこうぐらし"),
            (Kind::Title, "기생충"),
            (Kind::Member, "Đặng"),
            (Kind::Member, "Νικ\u{1f79}λας"),
        ],
        &[
            ("nguyen", "<member-1>"),
            ("Nguye\u{302}\u{303}n", "<member-1>"),
            ("か\u{3099}っこうく\u{3099}らし", "<title-1>"),
            (
                "\u{1100}\u{1175}\u{1109}\u{1162}\u{11bc}\u{110e}\u{116e}\u{11bc}",
                "<title-1>",
            ),
            ("dang", "<member-1>"),
            ("ΝΙΚΟΛΑΣ and Νικ\u{3cc}λας", "<member-1> and <member-1>"),
        ],
    );
}

#[test]
fn a_character_a_page_names_is_that_character() {
    read_as(
        &[
            (Kind::Device, "Anna's iPhone"),
            (Kind::Member, "Amélie"),
            (Kind::Member, "Bjørn"),
            (Kind::Member, "Weiß"),
        ],
        &[
            ("Anna&#39;s iPhone", "<device-1>"),
            (
                "Anna&#x27;s iPhone, Anna&amp;#39;s iPhone",
                "<device-1>, <device-1>",
            ),
            ("Am&eacute;lie", "<member-1>"),
            ("Bj&oslash;rn", "<member-1>"),
            ("Wei&szlig;", "<member-1>"),
            ("&lt;Amélie&gt;", "&lt;<member-1>&gt;"),
            ("Bjørn&amp;Amélie", "<member-1>&amp;<member-2>"),
        ],
    );
    untouched(
        &[(Kind::Member, "Amélie")],
        &[
            "&",
            "&;",
            "&#;",
            "&#x110000;",
            "&zz;",
            "&amp",
            "&eacutes;",
            "&eacuteeeeeeeee;",
        ],
    );
}

#[test]
fn what_tells_a_terminal_which_letters_to_write_with_is_no_part_of_a_name() {
    read_as(
        &HOUSE,
        &[
            ("\u{1b}(BAnna", "\u{1b}(B<member-1>"),
            ("\u{1b}(0Anna", "\u{1b}(0<member-1>"),
            ("\u{1b}7Anna\u{1b}8", "\u{1b}7<member-1>\u{1b}8"),
            (
                "\u{1b}[m\u{1b}(BAnna\u{1b}(",
                "\u{1b}[m\u{1b}(B<member-1>\u{1b}(",
            ),
        ],
    );
}

#[test]
fn an_address_before_a_path_on_it_is_shown_to_be_one() {
    read_as(
        &[(Kind::Address, "nas")],
        &[(
            "mounts nas:/volume1/media",
            "mounts <address-1>:/volume1/media",
        )],
    );
}

#[test]
fn a_name_that_stands_inside_a_longer_one_read_another_way_leaves_nothing_of_it() {
    read_as(
        &[(Kind::Member, "Huis"), (Kind::Member, r"HUIS\bert")],
        &[(r"HUIS\bert and huis", "<member-1> and <member-2>")],
    );
}

#[test]
fn a_title_of_one_ordinary_word_with_a_sign_is_found_as_it_is_written_and_not_in_a_sentence() {
    for (title, sentence) in [
        ("Don't", "services that don't answer"),
        ("It's", "it's not running"),
        ("You’ll", "you’ll need a key"),
    ] {
        let known = [(Kind::Title, title.to_owned())];
        let names = Names::of(&known, &[]);
        let read = |text: &str| names.replaced(text, Filenames::Replaced);
        assert_eq!(read(&format!("{title} was added")), "<title-1> was added");
        assert_eq!(read(sentence), sentence);
    }
    let known = [(Kind::Title, "It's You".to_owned())];
    let names = Names::of(&known, &[]);
    let read = names.replaced("grabbed it's.you.1080p", Filenames::Replaced);
    assert_eq!(read, "grabbed <title-1>.1080p");
    let known = [(Kind::Title, "Howl's".to_owned())];
    let names = Names::of(&known, &[]);
    let read = names.replaced("a copy of howl's", Filenames::Replaced);
    assert_eq!(read, "a copy of <title-1>", "howl is no ordinary word");
}
