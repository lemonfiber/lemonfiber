//! Refuse to build against a stack or an app this binary could not operate.
//!
//! Both are embedded, so a mismatched pairing is knowable at compile time — and a
//! build failure is the strongest available mitigation for the cost of keeping the
//! tool, the stack and the app in separate repositories. An incompatible pairing
//! cannot ship, because it cannot compile.
//!
//! The stack is the one `lemonfiber-bundled` assembles and carries from the bundle,
//! whose build refuses one the runtime's own parser does not read; this build holds
//! the app to the wire version this binary serves and to the commit the core pins for
//! it, and stages it for embedding without the files its tree keeps for itself.

use std::path::{Path, PathBuf};
use std::process::exit;

#[path = "build/app.rs"]
mod app;

/// Where the embedded app lives, from the workspace root.
const APP: &str = "assets/web";

/// What a built app says about itself, beside it.
const DECLARED: &str = "app.json";

/// Where the app is staged for embedding, beneath this build's output; `carried.rs`
/// embeds `$OUT_DIR/web`.
const STAGED: &str = "web";

// The contract the web app is held to, read from the file the api crate declares
// its path in, so the path is written once.
include!("../lemonfiber-api/src/contract/path.rs");

include!("../lemonfiber-core/src/frontend/kept.rs");

fn main() {
    app_speaks_this_version();
    app_as_pinned();
    app_staged();
}

/// Refuse to build against an app speaking a wire version this binary does not.
///
/// The same argument the stack above rests on, for the other embedded thing: a
/// mismatched pairing is knowable while it is still a compile error, and a build
/// failure is the strongest mitigation available for the cost of keeping the tool
/// and its interface in separate repositories.
///
/// **A build with no app is not a mismatch.** The submodule is absent from a clone
/// that has not been told to fetch it and from a build that deliberately carries no
/// app, and both are arrangements this product supports — the surface says there is
/// no app rather than answering with an empty document. So nothing here refuses an
/// absence; what it refuses is an app that is present and speaks something else.
fn app_speaks_this_version() {
    let root = workspace_root();
    let declared = root.join(APP).join(DECLARED);
    let contract = root.join(CONTRACT_DIR).join(INDEX);

    println!("cargo::rerun-if-changed={}", declared.display());
    println!("cargo::rerun-if-changed={}", contract.display());

    let Ok(app) = std::fs::read_to_string(&declared) else {
        return;
    };

    let Some(speaks) = version_in(&app) else {
        refuse(&[
            "the embedded app does not say which wire version it speaks",
            "",
            &format!("Read: {}", declared.display()),
            "It is written by the app's own build. A tree without it is one that was",
            "assembled by hand rather than published, and this build cannot tell what",
            "it would be talking to.",
        ]);
    };

    let Some(serves) = std::fs::read_to_string(&contract)
        .as_deref()
        .ok()
        .and_then(version_in)
    else {
        refuse(&[
            "this build cannot read the wire version it serves",
            "",
            &format!("Read: {}", contract.display()),
            "The contract artefact is generated. Run `just contract`.",
        ]);
    };

    if speaks != serves {
        refuse(&[
            "the embedded app speaks a wire version this binary does not serve",
            "",
            &format!("The app says {speaks} and this binary serves {serves}."),
            "",
            &format!("App: {}", declared.display()),
            "Move the app pin to a build of the version this binary serves, or take",
            "the binary to the version the app speaks. Shipping the pair would put a",
            "browser in front of a server that answers it in another language.",
        ]);
    }
}

/// Refuse to embed an app that cannot be shown to be exactly the commit the core pins
/// for it, file for file as it would be embedded. An app that cannot be compared is not
/// embedded either; an empty directory is no app, and passes.
fn app_as_pinned() {
    let root = workspace_root();
    let app = Path::new(APP);
    for watched in app::watched(&root, app) {
        println!("cargo::rerun-if-changed={}", watched.display());
    }
    let why = match app::as_committed(&root, app, kept_by_the_tree) {
        Ok(app::Checked::Empty | app::Checked::AsCommitted) => return,
        Err(app::Unchecked::Unread(why)) => vec![format!("It cannot be read: {why}")],
        Err(app::Unchecked::NoGit(why)) => vec![
            format!("`git` cannot be run to compare it with its commit: {why}"),
            "An app that cannot be compared is not embedded. Install git, or empty".to_owned(),
            format!("{APP} to build with no app."),
        ],
        Err(app::Unchecked::NoCheckout(why)) => vec![
            format!("It is not a checkout of its own, so it has no commit to compare with: {why}"),
            format!(
                "Run `git submodule update --init {APP}`, or empty {APP} to build with no app."
            ),
        ],
        Err(app::Unchecked::NoPin(why)) => vec![
            format!("Which commit it must be is unknown: {why}"),
            format!("Build from a checkout of the core, or empty {APP} to build with no app."),
        ],
        Err(app::Unchecked::Unanswered(why)) => {
            vec![format!("git could not compare it with its commit: {why}")]
        }
        Err(app::Unchecked::NotPinned {
            pinned,
            checked_out,
        }) => vec![
            format!("{checked_out} is checked out there, and the core pins {pinned}."),
            format!(
                "Run `git submodule update {APP}` to check the pin out, or `git add {APP}` to pin"
            ),
            "the commit checked out.".to_owned(),
        ],
        Err(app::Unchecked::Differs(differs)) => {
            let mut why = vec!["Its files are not the commit's:".to_owned()];
            why.extend(differs.into_iter().map(|one| format!("  {one}")));
            why.push(format!("Run `git -C {APP} status` to see what changed."));
            why
        }
    };
    let mut lines = vec![
        "the app this build would embed is not shown to be the commit the core pins".to_owned(),
        String::new(),
        format!("App: {}", root.join(APP).display()),
    ];
    lines.extend(why);
    refuse(&lines.iter().map(String::as_str).collect::<Vec<_>>());
}

/// Copy the app into this build's output without a file its tree keeps for itself or
/// one reached through a link, so what the binary embeds is the app's own files and
/// nothing beside them: what a directory the frontend is pointed at would serve.
///
/// A submodule's checkout holds a `.git` file naming where the core's repository keeps
/// it, and a published tree carries a `.gitattributes`; neither is the app's.
fn app_staged() {
    let from = workspace_root().join(APP);
    println!("cargo::rerun-if-changed={}", from.display());
    let to = PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default()).join(STAGED);
    let cleared = match std::fs::remove_dir_all(&to) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    };
    if let Err(error) = cleared.and_then(|()| staged(&from, &to)) {
        refuse(&[
            "the embedded app cannot be staged for embedding",
            "",
            &format!("From: {}", from.display()),
            &format!("To: {}", to.display()),
            &format!("Why: {error}"),
        ]);
    }
}

/// Every plain file beneath `from` copied to the same place beneath `to`, but those
/// with a name the tree keeps for itself on the way, and any reached through a link.
fn staged(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for file in lemonfiber_platform::fs::plain_files(from, kept_by_the_tree)? {
        let into = to.join(&file);
        if let Some(directory) = into.parent() {
            std::fs::create_dir_all(directory)?;
        }
        std::fs::copy(from.join(&file), into)?;
    }
    Ok(())
}

/// The wire version a generated document declares: its top-level `api_version`.
///
/// Both documents are written by a serialiser, so they are read by a parser. A
/// document that is not JSON, or has no whole number there, declares nothing.
fn version_in(text: &str) -> Option<u32> {
    let document: serde_json::Value = serde_json::from_str(text).ok()?;
    let version = document.get("api_version")?.as_u64()?;
    u32::try_from(version).ok()
}

/// The workspace root, so paths in messages are the ones a reader recognises
/// rather than a walk back up out of this crate.
fn workspace_root() -> PathBuf {
    let crate_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let Some(root) = crate_dir.parent().and_then(Path::parent) else {
        refuse(&["this crate is not two directories below a workspace root"]);
    };
    root.to_path_buf()
}

/// Stop the build, explaining what to do about it.
///
/// Written as `cargo::error` lines so the message survives Cargo's own framing
/// rather than being buried in a panic's backtrace.
fn refuse(lines: &[&str]) -> ! {
    for line in lines {
        println!("cargo::error={line}");
    }
    exit(1);
}
