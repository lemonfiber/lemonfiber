//! An arm whose substitute imports, carried on past the grab: the news server holding its
//! album's files, the Usenet client pointed at it as the operator points it at their
//! provider, and the release read back downloaded, traced to the import and held in the
//! curator's library.

use super::core::{strings_under, Core};
use super::site::Carried;
use super::{
    album, http, library, news, published, step, waited, Asked, Downloads, GRAB_WITHIN, IMPORTED,
};

/// The Usenet client an arm that imports downloads through, and where its port is
/// declared.
const NEWS_CLIENT: &str = "sabnzbd";

/// The credential the Usenet client's key is held under.
const NEWS_CLIENT_KEY: &str = "sabnzbd:upstream-key";

/// The name the Usenet client holds the run's news server under.
const SERVER: &str = "lemonfiber-arm";

/// The extension of each file an imported album is held in.
const FILED: &str = "flac";

/// The news server holding the files of the album `asked` is for, answering on `gateway`
/// alone, where the arm downloads over Usenet.
///
/// # Panics
///
/// Where `asked` names no album, the arm does not download over Usenet, or `gateway` is not
/// an address.
pub fn news_served(gateway: &str, asked: &Asked, downloads: &Downloads) -> Option<news::News> {
    assert!(asked.album.is_some(), "{} names no album", asked.media);
    assert_eq!(downloads.carried, Carried::Nzb, "{}", asked.media);
    let host = gateway.parse::<std::net::IpAddr>();
    assert!(host.is_ok(), "{gateway}: {host:?}");
    news::News::serving(host.ok()?, asked.release, &asked.album?.files())
}

/// The Usenet client told to download through `news`, as the operator gives it their
/// provider: the server added in the client's own settings, signed in to with the run's
/// account.
///
/// # Panics
///
/// Where the client's key is not revealed, the bundle names no port for it, or the client
/// does not hold the server once told.
pub fn pointed_at(core: &Core, news: &news::News) {
    let revealed = core.run(
        &["credentials", "--reveal", NEWS_CLIENT_KEY, "--confirm"],
        "",
    );
    step(&revealed, "the Usenet client's key");
    let key = strings_under(&revealed.said, "value").into_iter().next();
    assert!(key.is_some(), "no key revealed:\n{}", revealed.printed);
    let port = published(NEWS_CLIENT, NEWS_CLIENT);
    assert!(port.is_some(), "the bundle names no port for {NEWS_CLIENT}");
    let (Some(key), Some(port)) = (key, port) else {
        return;
    };
    let told = http::call(
        "GET",
        port,
        &format!(
            "/api?mode=set_config&section=servers&keyword={SERVER}&host={}&port={}\
             &username={}&password={}&connections=1&ssl=0&enable=1&output=json&apikey={key}",
            news.host,
            news.port,
            news::USER,
            news::PASSWORD,
        ),
        "",
        None,
    )
    .map_err(|_| format!("{NEWS_CLIENT}'s settings could not be reached"));
    assert!(
        told.as_ref()
            .is_ok_and(|told| told.status == 200 && told.body.contains(&news.host.to_string())),
        "{NEWS_CLIENT} was not told of the news server: {:?}",
        told.map(|told| told.status)
    );
}

/// The release downloaded from `news` and imported: every article fetched, the core's trace
/// of `asked` reaching the import, and each file of its album held in the library of its
/// media beneath `root`.
///
/// # Panics
///
/// Where any of those does not come within [`GRAB_WITHIN`].
pub fn imported(core: &Core, root: &std::path::Path, asked: &Asked, news: &news::News) {
    let files = asked.album.map(album::Album::files).unwrap_or_default();
    assert!(
        waited(GRAB_WITHIN, || news.fetched() >= files.len()),
        "the news server served {} of {} articles",
        news.fetched(),
        files.len()
    );
    assert!(
        waited(GRAB_WITHIN, || {
            strings_under(&core.run(&["trace", asked.traced], "").said, "furthest")
                .iter()
                .any(|stage| IMPORTED.contains(&stage.as_str()))
        }),
        "no trace of {} reached the import",
        asked.traced
    );
    let library = library(root, asked.media);
    let held = held_in(&library, FILED);
    assert!(
        held >= files.len(),
        "{} holds {held} of the album's {} files",
        library.display(),
        files.len()
    );
}

/// How many files beneath `folder`, at any depth, end in `extension`.
fn held_in(folder: &std::path::Path, extension: &str) -> usize {
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .map(|path| {
            if path.is_dir() {
                held_in(&path, extension)
            } else {
                usize::from(path.extension().is_some_and(|found| found == extension))
            }
        })
        .sum()
}
