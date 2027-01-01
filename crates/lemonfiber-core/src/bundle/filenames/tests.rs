//! The lines are the services' own: each message as its source writes it, filled in with a
//! made-up title.

use std::collections::BTreeSet;

use super::{known_as, named};
use crate::bundle::{Filenames, Marks, Terms, prose};

/// The words of the made-up title, none of which may be read anywhere.
const TITLE: [&str; 4] = ["Zilverschip", "Boven", "Water", "Marguerite"];

const FOLDER: &str = "/data/media/tv/Zilverschip Boven Water (2019) [tvdb-81189]/Season 01";
const FILE: &str = "Zilverschip Boven Water - S01E02 - Marguerite's Reis [WEBDL-1080p].mkv";

fn marks() -> Marks {
    Marks::from_salt((b'a'..=b'p').collect())
}

fn told(line: &str) -> String {
    let terms = Terms {
        filenames: Filenames::Replaced,
        ..Terms::default()
    };
    prose(line, &marks(), &terms)
}

/// Where the file named in these messages was fetched to.
const FETCHED: &str = "/data/usenet/Zilverschip.Boven.Water.S01E02.1080p.WEB/zilverschip boven.mkv";

/// A message of a service that names a file: the service, the message, and what of it stays.
type Line = (&'static str, String, &'static str);

/// Each message that names a file, of every service.
fn lines() -> Vec<Line> {
    let whole = format!("{FOLDER}/{FILE}");
    [curated(&whole), fetching(&whole), served(&whole)].concat()
}

/// Those of the curators.
fn curated(whole: &str) -> Vec<Line> {
    let fetched = FETCHED;
    vec![
        (
            "sonarr",
            format!("[Debug] EpisodeFileMovingService: Moving episode file: {fetched} to {whole}"),
            "Moving episode file: ",
        ),
        (
            "sonarr",
            format!(
                "[Debug] EpisodeFileMovingService: Attempting to hardlink episode file: {fetched} to {whole}"
            ),
            "Attempting to hardlink episode file: ",
        ),
        (
            "sonarr",
            format!("[Warn] ImportApprovedEpisodes: Couldn't import episode {whole}"),
            "Couldn't import episode ",
        ),
        (
            "sonarr",
            format!(
                "[Warn] DownloadedEpisodesImportService: Unable to parse file on import: [{whole}]"
            ),
            "Unable to parse file on import: [",
        ),
        (
            "sonarr",
            format!("[Debug] DownloadedEpisodesImportService: Unknown Series for file: {FILE}"),
            "Unknown Series for file: ",
        ),
        (
            "sonarr",
            format!("[Error] ImportDecisionMaker: Couldn't import file. {whole}"),
            "Couldn't import file. ",
        ),
        (
            "sonarr",
            format!("[Debug] DiskTransferService: HardLinkOrCopy [{fetched}] > [{whole}]"),
            "HardLinkOrCopy [",
        ),
        (
            "sonarr",
            format!(
                "[Warn] DiskTransferService: Hardlinking from '{fetched}' to '{whole}' failed, fallback to copy."
            ),
            "failed, fallback to copy.",
        ),
        (
            "sonarr",
            format!(
                "[Debug] DiskTransferService: File move incomplete, waiting in case filesystem is not synchronized. [{whole}] was 12 bytes long instead of the expected 90."
            ),
            "was 12 bytes long instead of the expected 90.",
        ),
        (
            "radarr",
            format!("[Debug] MovieFileMovingService: Copying movie file: {fetched} to {whole}"),
            "Copying movie file: ",
        ),
        (
            "radarr",
            format!("[Info] MediaFileDeletionService: Deleting movie file: {whole}"),
            "Deleting movie file: ",
        ),
    ]
}

/// Those of the download clients.
fn fetching(whole: &str) -> Vec<Line> {
    let fetched = FETCHED;
    vec![
        (
            "sabnzbd",
            format!("DEBUG::[filesystem:975] Moving (overwrite: False) {fetched} => {whole}"),
            "Moving (overwrite: False) ",
        ),
        (
            "sabnzbd",
            format!("DEBUG::[filesystem:1075] Renaming \"{fetched}\" to \"{whole}\""),
            "Renaming \"",
        ),
        (
            "sabnzbd",
            format!("DEBUG::[newsunpack:588] rar_unpack(): Newfiles: ['{fetched}', \"{whole}\"]"),
            "Newfiles: ['",
        ),
        (
            "sabnzbd",
            format!("INFO::[deobfuscate_filenames:79] Skipping par2 rename of {fetched} to {FILE}"),
            "Skipping par2 rename of ",
        ),
        (
            "qbittorrent",
            format!(
                "(W) File error alert. Torrent: \"{FILE}\". File: \"{whole}\". Reason: \"No space left on device\""
            ),
            "Reason: \"No space left on device\"",
        ),
        (
            "qbittorrent",
            format!("(N) Added new torrent. Torrent: \"{FILE}\""),
            "Added new torrent. Torrent: \"",
        ),
    ]
}

/// Those of the media server.
fn served(whole: &str) -> Vec<Line> {
    vec![
        (
            "jellyfin",
            format!(
                "[INF] [41] TranscodeManager: /usr/lib/jellyfin-ffmpeg/ffmpeg -analyzeduration 200M -i file:\"{whole}\" -map 0:0"
            ),
            "/usr/lib/jellyfin-ffmpeg/ffmpeg -analyzeduration 200M -i file:\"",
        ),
        (
            "jellyfin",
            format!("[ERR] [12] LibraryManager: Error resolving path \"{whole}\""),
            "Error resolving path \"",
        ),
        (
            "jellyfin",
            format!(
                "[DBG] [12] FFProbeVideoInfo: Disabling embedded text subtitles for {whole} due to DisableEmbeddedTextSubtitles setting"
            ),
            "due to DisableEmbeddedTextSubtitles setting",
        ),
    ]
}

#[test]
fn no_word_of_a_title_is_left_of_a_file_in_any_line_a_service_writes() {
    for (service, line, stays) in lines() {
        let said = told(&format!("{service} | {line}"));
        for word in TITLE {
            assert!(
                !said.to_lowercase().contains(&word.to_lowercase()),
                "{word} is left in: {said}"
            );
        }
        assert!(said.contains(stays), "{stays:?} is gone from: {said}");
        assert!(said.starts_with(&format!("{service} | ")), "{said}");
    }
}

#[test]
fn one_file_has_one_stand_in_wherever_and_however_a_log_names_it() {
    let log: Vec<String> = lines().into_iter().map(|(_, line, _)| line).collect();
    let log = log.join("\n");
    let named = log.matches(FILE).count();
    assert!(named >= lines().len(), "{named}");
    assert_eq!(told(&log).matches(&marks().of(FILE)).count(), named);
}

#[test]
fn a_name_with_nothing_before_it_but_a_sentence_takes_the_sentence_with_it() {
    assert_eq!(
        told("Importing Zilverschip Boven.mkv now"),
        format!("{} now", marks().of("Importing Zilverschip Boven.mkv"))
    );
}

#[test]
fn a_bracket_nothing_opened_encloses_no_name() {
    assert_eq!(
        told("could not read: Zilverschip Boven.mkv) again"),
        format!(
            "could not read: {}) again",
            marks().of("Zilverschip Boven.mkv")
        )
    );
}

#[test]
fn and_has_the_stand_in_of_the_file_another_line_names_for_certain() {
    let said = told("found /tv/Zilverschip Boven.mkv\nImporting Zilverschip Boven.mkv now");
    let mark = marks().of("Zilverschip Boven.mkv");
    assert_eq!(said, format!("found {mark}\n{mark} now"));
}

#[test]
fn a_shorter_name_is_not_taken_for_a_longer_one_that_ends_in_it() {
    let known: BTreeSet<String> = ["Water.mkv", "Boven Water.mkv"].map(str::to_owned).into();
    assert_eq!(
        known_as(&known, "saw Boven Water.mkv").map(String::as_str),
        Some("Boven Water.mkv")
    );
    assert_eq!(known_as(&known, "Onderwater.mkv"), None);
}

#[test]
fn a_share_and_a_drive_are_paths_too() {
    for path in [
        r"\\nas\films\Zilverschip Boven.mkv",
        r"D:\films\Zilverschip Boven.mkv",
    ] {
        assert_eq!(
            told(&format!("could not read {path}, skipped")),
            format!(
                "could not read {}, skipped",
                marks().of("Zilverschip Boven.mkv")
            )
        );
    }
}

#[test]
fn what_follows_a_name_is_read_for_credentials_all_the_same() {
    let said = told("GET http://nas:8080/films/Zilverschip.mkv?apikey=letmein&x=1 200");
    assert!(!said.contains("letmein"), "{said}");
    assert!(!said.contains("Zilverschip"), "{said}");
    assert!(said.ends_with(" 200"), "{said}");
}

#[test]
fn words_about_files_name_none() {
    for line in [
        "No playable .vob files found in DVD structure, skipping FFprobe.",
        "matched *.mkv in the folder",
        "read lemonfiber.log and config.isolated",
        "version 1.2.3 of app.moved",
        "",
    ] {
        assert_eq!(named(line), Vec::new(), "{line}");
        assert_eq!(told(line), line);
    }
}
