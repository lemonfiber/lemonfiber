use super::{AUDIOBOOKS, BOOKS, COMICS, Kind, MEDIA, MUSIC, PODCASTS, TitleKind, offered};

fn declared(of: &[&str]) -> Vec<String> {
    of.iter().map(|&media| media.to_owned()).collect()
}

#[test]
fn television_and_film_are_each_their_own_kind() {
    assert_eq!(Kind::of_declared(&declared(&["tv"])), Some(Kind::Tv));
    assert_eq!(
        Kind::of_declared(&declared(&["movies"])),
        Some(Kind::Movies)
    );
}

/// Music and books are filed by no kind of video, so a service filing only them has
/// none, rather than a default that would file it as something it is not.
#[test]
fn a_service_filing_no_video_is_no_kind() {
    for media in [&["music"][..], &["books"], &[]] {
        assert_eq!(Kind::of_declared(&declared(media)), None);
    }
}

/// A service filing both is filed as television, in whichever order it declares them.
#[test]
fn a_service_filing_both_is_television() {
    assert_eq!(
        Kind::of_declared(&declared(&["tv", "movies"])),
        Some(Kind::Tv)
    );
    assert_eq!(
        Kind::of_declared(&declared(&["movies", "tv"])),
        Some(Kind::Tv)
    );
}

#[test]
fn nothing_offered_is_said_as_nothing() {
    assert_eq!(offered::<&str>(&[]), "");
}

#[test]
fn a_single_word_is_offered_on_its_own() {
    assert_eq!(offered(&["lossless"]), "lossless");
}

#[test]
fn two_words_are_offered_as_one_or_the_other() {
    assert_eq!(offered(&["tv", "movies"]), "tv or movies");
}

#[test]
fn three_or_more_words_are_listed_with_the_last_offered_after_or() {
    assert_eq!(
        offered(&["compact", "lossless", "hi-res"]),
        "compact, lossless, or hi-res"
    );
    assert_eq!(
        offered(&[
            "tv".to_owned(),
            "movies".to_owned(),
            "music".to_owned(),
            "books".to_owned()
        ]),
        "tv, movies, music, or books"
    );
}

#[test]
fn every_kind_a_curator_files_is_read_from_what_it_declares_video_first() {
    assert_eq!(
        TitleKind::of_declared(&declared(&["music"])),
        Some(TitleKind::Music)
    );
    assert_eq!(
        TitleKind::of_declared(&declared(&["books"])),
        Some(TitleKind::Books)
    );
    assert_eq!(
        TitleKind::of_declared(&declared(&["books", "music", "movies"])),
        Some(TitleKind::Movies)
    );
    assert_eq!(TitleKind::of_declared(&declared(&["comics"])), None);
    assert_eq!(
        TitleKind::of_declared(&declared(&["audiobooks", "podcasts"])),
        None
    );
}

#[test]
fn every_kind_a_service_serves_is_read_from_what_it_declares_in_one_order() {
    assert_eq!(
        TitleKind::declared(&declared(&["podcasts", "audiobooks"])),
        [TitleKind::Audiobooks, TitleKind::Podcasts]
    );
    assert_eq!(
        TitleKind::declared(&declared(&["comics", "books"])),
        [TitleKind::Books, TitleKind::Comics]
    );
    assert_eq!(
        TitleKind::declared(&declared(&["comics"])),
        [TitleKind::Comics]
    );
    assert_eq!(TitleKind::declared(&declared(&MEDIA)), TitleKind::ALL);
}

/// Every kind of title is one of the manifest's media types, written as that type.
#[test]
fn every_kind_of_title_is_written_as_the_media_type_it_names() {
    for kind in TitleKind::ALL {
        assert!(MEDIA.contains(&kind.media_type()), "{kind:?}");
        assert_eq!(
            serde_json::to_value(kind).ok(),
            Some(serde_json::Value::String(kind.media_type().to_owned()))
        );
    }
    assert!(
        TitleKind::CURATED
            .iter()
            .all(|kind| TitleKind::ALL.contains(kind))
    );
}

#[test]
fn each_kind_names_its_media_type_its_item_and_whether_it_is_video() {
    let named: Vec<(&str, &str, Option<Kind>)> = TitleKind::ALL
        .into_iter()
        .map(|kind| (kind.media_type(), kind.noun(), kind.video()))
        .collect();
    assert_eq!(
        named,
        [
            ("tv", "series", Some(Kind::Tv)),
            ("movies", "film", Some(Kind::Movies)),
            (MUSIC, "album", None),
            (BOOKS, "book", None),
            (COMICS, "comic", None),
            (AUDIOBOOKS, "audiobook", None),
            (PODCASTS, "podcast", None),
        ]
    );
    for kind in Kind::ALL {
        assert_eq!(TitleKind::from(kind).video(), Some(kind));
        assert_eq!(TitleKind::from(kind).media_type(), kind.media_type());
    }
}

#[test]
fn each_music_format_costs_more_an_hour_than_the_one_before_it() {
    let rates: Vec<u64> = super::Format::ALL
        .iter()
        .map(|format| format.bytes_per_hour())
        .collect();
    assert!(
        rates.windows(2).all(|pair| pair.first() < pair.last()),
        "{rates:?}"
    );
    assert_eq!(super::Format::Lossless.bytes_per_hour(), 450_000_000);
}

#[test]
fn every_size_an_hour_is_stated_as_the_range_it_is_counted_from() {
    let video: Vec<String> = super::preset::Preset::ALL
        .iter()
        .map(|preset| preset.consequence().size_per_hour)
        .collect();
    assert_eq!(
        video,
        [
            "about 476.8–953.7 MiB per hour",
            "about 1.9–2.8 GiB per hour",
            "about 3.7–5.6 GiB per hour",
            "about 9.3–23.3 GiB per hour",
        ]
    );
    let music: Vec<String> = super::Format::ALL
        .iter()
        .map(|format| format.consequence().size_per_hour)
        .collect();
    assert_eq!(
        music,
        [
            "about 124.0–143.1 MiB per hour",
            "about 286.1–572.2 MiB per hour",
            "about 1.4–2.3 GiB per hour",
        ]
    );
}

#[test]
fn a_representative_hour_stands_in_the_middle_of_its_range() {
    let hours: Vec<u64> = super::preset::Preset::ALL
        .iter()
        .map(|preset| preset.bytes_per_hour())
        .collect();
    assert_eq!(
        hours,
        [750_000_000, 2_500_000_000, 5_000_000_000, 17_500_000_000]
    );
}
