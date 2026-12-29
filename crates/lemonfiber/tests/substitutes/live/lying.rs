//! An image built with links, asked of the engine as a start asks it: each path a link leads
//! over the program that holds a service back is told, and one no link touches is not.

use lemonfiber_adapters::Daemon;
use lemonfiber_core::fence::WAITING_IN;
use lemonfiber_core::ports::docker::{Images as _, Led};
use lemonfiber_fixtures::scratch::Scratch;

use super::guarding::{docker, TOOLS};

/// The image, on this machine alone.
const LINKED: &str = "lemonfiber-arm-linked";

/// The engine's own socket.
const SOCKET: &str = "/var/run/docker.sock";

/// Hold the engine to telling each link of an image that leads a mount over the waiting
/// program: one straight to it, one through a folder above it, and one a volume lies behind.
///
/// # Panics
///
/// Where the image cannot be built, or the engine tells another answer.
pub(super) fn told() {
    let built = Scratch::new("arm-linked");
    let recipe = format!(
        "FROM {TOOLS}\nRUN mkdir {WAITING_IN} /plain && ln -s {WAITING_IN} /straight \
         && ln -s / /above && ln -s {WAITING_IN} /kept\nVOLUME /kept/beneath\n"
    );
    let wrote = std::fs::write(built.path().join("Dockerfile"), recipe);
    assert!(wrote.is_ok(), "{wrote:?}");
    let made = docker(&["build", "-q", "-t", LINKED, &built.path().to_string_lossy()]);
    assert!(made.is_ok(), "{made:?}");

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build();
    let asked: Vec<String> = [
        WAITING_IN,
        "/straight",
        "/above/lemonfiber",
        "/plain",
        "/new",
    ]
    .map(str::to_owned)
    .to_vec();
    let lying = runtime.map_err(|why| why.to_string()).and_then(|runtime| {
        runtime
            .block_on(Daemon::at(std::path::Path::new(SOCKET)).lying(LINKED, &asked))
            .map_err(|why| why.to_string())
    });
    let removed = docker(&["rmi", LINKED]);
    assert!(removed.is_ok(), "{removed:?}");

    let led = |path: &str, to: &str| Led {
        path: path.to_owned(),
        to: to.to_owned(),
    };
    assert_eq!(
        lying.map(|lying| lying.led),
        Ok(vec![
            led("/straight", WAITING_IN),
            led("/above/lemonfiber", WAITING_IN),
            led("/kept/beneath", &format!("{WAITING_IN}/beneath")),
        ])
    );
}
