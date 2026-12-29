//! Assemble the stack the default bundle declares into one manifest text and its pins
//! into Rust, or refuse to build.
//!
//! The bundle is read by `lemonfiber-bundle`, which holds every copy to its pin. Each
//! part it assembles becomes a stack service; each part it installs is kept as its own
//! copy declares the service it takes the place of, until the part moves. What reads the stack at
//! compile time — the vocabulary the bundled services publish, the names a plugin may
//! not take — reads that text, and a stack the manifest reader refuses is refused
//! here, while it is still a compile error. The pins and the first-party set the core
//! trusts are written out beside it, so neither is typed by hand, and so is what runs
//! of the stack (`build/carried.rs`), which the binary embeds. Before any of it, every
//! pinned copy is held to its own recordings (`build/conforming.rs`).

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::exit;

#[path = "build/carried.rs"]
mod carried;
#[path = "build/conforming.rs"]
mod conforming;

/// Where the catalogue holding the default bundle lives, from this crate.
const CATALOGUE: &str = "../../assets/plugins";

/// What earlier releases pinned, generated from their tags, from this crate.
const EARLIER: &str = "earlier.toml";

/// Every copy withdrawn from what earlier releases pinned, from this crate.
const WITHDRAWN: &str = "withdrawn.toml";

/// Where what runs of the stack is written, beneath this build's output.
const CARRIED: &str = "stack";

fn main() {
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default());
    let catalogue = Path::new(env!("CARGO_MANIFEST_DIR")).join(CATALOGUE);
    let notices = pictures(&catalogue, &out);
    let held = bundle(&catalogue, &out);
    earlier(Path::new(env!("CARGO_MANIFEST_DIR")), &held, &out);
    let unpassed = conforming::unpassed(
        &catalogue.join(lemonfiber_bundle::COPIES),
        held.iter().map(|one| one.pin.id.as_str()),
    );
    if !unpassed.is_empty() {
        eprintln!(
            "error: a plugin the bundle pins does not answer every case of the contracts it \
             speaks\n\n{}\n",
            unpassed.join("\n")
        );
        exit(1);
    }
    let text = stack(&catalogue, &held, &out);
    carried::stack(
        &catalogue,
        &catalogue.join(lemonfiber_bundle::COPIES),
        &text,
        (&held, &notices),
        &out,
    );
}

/// What earlier releases pinned of each plugin in `held`, read from the list and the
/// withdrawals at `from`, written as Rust into `earlier.rs` in `out`.
fn earlier(from: &Path, held: &[lemonfiber_bundle::Held], out: &Path) {
    let read = |file: &str| {
        let at = from.join(file);
        println!("cargo::rerun-if-changed={}", at.display());
        std::fs::read_to_string(&at).unwrap_or_else(|unread| {
            refuse(
                "what earlier releases pinned cannot be read",
                &unread.to_string(),
                &at,
            )
        })
    };
    let pins: Vec<lemonfiber_bundle::Pin> = held.iter().map(|one| one.pin.clone()).collect();
    let copies = lemonfiber_bundle::earlier(&read(EARLIER), &read(WITHDRAWN), &pins)
        .unwrap_or_else(|refused| {
            refuse(
                "what earlier releases pinned is not what a build can carry",
                &refused.to_string(),
                from,
            )
        });
    let (mut every, mut trusted) = (String::new(), String::new());
    for one in held {
        let _ = writeln!(trusted, "    {},", first_party(one));
    }
    for one in &copies {
        let named = named(&one.id, &one.manifest, &one.tree);
        let _ = writeln!(
            every,
            "    Earlier {{ first_party: {named}, release: {:?}, withdrawn: {:?} }},",
            one.release, one.withdrawn
        );
        if one.withdrawn.is_none() {
            let _ = writeln!(trusted, "    {named},");
        }
    }
    let text = format!(
        "/// Every copy the bundle of an earlier release pinned of a plugin this build pins.\n\
         pub const EARLIER: &[Earlier] = &[\n{every}];\n\n\
         /// Every copy an installed plugin is trusted as first-party at: each this build\n\
         /// pins, then each an earlier release pinned that was not withdrawn.\n\
         pub const TRUSTED: &[FirstParty] = &[\n{trusted}];\n"
    );
    if let Err(unwritten) = std::fs::write(out.join("earlier.rs"), text) {
        eprintln!("error: what earlier releases pinned could not be written: {unwritten}");
        exit(1);
    }
}

/// `one`'s id and digests as the Rust that names them.
fn first_party(one: &lemonfiber_bundle::Held) -> String {
    named(
        &one.pin.id,
        &one.digest(),
        one.pin.tree.as_deref().unwrap_or_default(),
    )
}

/// A plugin's id and digests as the Rust that names them.
fn named(id: &str, manifest: &str, tree: &str) -> String {
    format!("FirstParty {{ plugin: {id:?}, manifest: {manifest:?}, tree: {tree:?} }}")
}

/// The stack the bundle at `catalogue` declares, with each part it installs kept as its
/// copy declares it, assembled into `stack.toml` in `out`.
fn stack(catalogue: &Path, held: &[lemonfiber_bundle::Held], out: &Path) -> String {
    let declared =
        std::fs::read_to_string(catalogue.join(lemonfiber_bundle::FILE)).unwrap_or_else(|unread| {
            refuse("the bundle cannot be read", &unread.to_string(), catalogue)
        });
    let text = lemonfiber_bundle::assembled(&declared, held, env!("CARGO_PKG_VERSION"))
        .and_then(|assembled| lemonfiber_bundle::kept(&assembled, held))
        .unwrap_or_else(|refused| {
            refuse(
                "the bundle's stack cannot be assembled",
                &refused.join("\n"),
                catalogue,
            )
        });
    if let Err(unreadable) = lemonfiber_manifest::Manifest::from_toml(&text) {
        refuse(
            "the bundle's stack is not one lemonfiber reads",
            &unreadable.to_string(),
            catalogue,
        );
    }
    if let Err(unwritten) = std::fs::write(out.join("stack.toml"), &text) {
        eprintln!("error: the assembled manifest could not be written: {unwritten}");
        exit(1);
    }
    text
}

/// The dashboard's pictures in `catalogue`, held to their digests, written as Rust into
/// `pictures.rs` in `out`; each licence they are shipped under and the index naming what is
/// under which, by its path beside them.
fn pictures(catalogue: &Path, out: &Path) -> Vec<String> {
    let at = catalogue.join(lemonfiber_bundle::PICTURES);
    println!("cargo::rerun-if-changed={}", at.display());
    let read = lemonfiber_bundle::pictures(catalogue).unwrap_or_else(|refused| {
        refuse(
            "the dashboard's pictures cannot be read",
            &refused.to_string(),
            catalogue,
        )
    });
    let rows = read.files.keys().fold(String::new(), |mut rows, name| {
        let _ = writeln!(
            rows,
            "    ({name:?}, include_bytes!({:?})),",
            at.join(name).display().to_string()
        );
        rows
    });
    let text = format!(
        "/// Every picture the dashboard shows, by its file's name.\n\
         pub const PICTURES: &[(&str, &[u8])] = &[\n{rows}];\n"
    );
    if let Err(unwritten) = std::fs::write(out.join("pictures.rs"), text) {
        eprintln!("error: the dashboard's pictures could not be written: {unwritten}");
        exit(1);
    }
    read.notices.into_keys().collect()
}

/// Stop the build, saying `what` and why, at `at`.
fn refuse(what: &str, why: &str, at: &Path) -> ! {
    eprintln!("error: {what}\n\n{why}\n");
    eprintln!("At: {}", at.display());
    eprintln!("If the directory is empty, the submodule is not populated:");
    eprintln!("  git submodule update --init --recursive");
    exit(1);
}

/// The default bundle's copies, held to their pins, with the pins written as Rust into
/// `bundle.rs` in `out`.
fn bundle(catalogue: &Path, out: &Path) -> Vec<lemonfiber_bundle::Held> {
    println!(
        "cargo::rerun-if-changed={}",
        catalogue.join(lemonfiber_bundle::FILE).display()
    );
    println!(
        "cargo::rerun-if-changed={}",
        catalogue.join(lemonfiber_bundle::COPIES).display()
    );

    let (declared, held) = lemonfiber_bundle::read(catalogue).unwrap_or_else(|refused| {
        refuse(
            "the embedded bundle cannot be read",
            &refused.to_string(),
            catalogue,
        )
    });

    let copies = catalogue.join(lemonfiber_bundle::COPIES);
    let fence = declared
        .fence
        .as_ref()
        .map(lemonfiber_bundle::Image::reference);
    let egress = declared
        .egress
        .as_ref()
        .map(lemonfiber_bundle::Image::reference);
    if let Err(unwritten) = std::fs::write(
        out.join("bundle.rs"),
        rust(&held, fence.as_deref(), egress.as_deref(), &copies),
    ) {
        eprintln!("error: the bundle's pins could not be written: {unwritten}");
        exit(1);
    }
    held
}

/// `held` and the `fence` and `egress` images the bundle pins as the constants `lib.rs`
/// includes, an installed plugin's tree included from its copy under `copies`.
fn rust(
    held: &[lemonfiber_bundle::Held],
    fence: Option<&str>,
    egress: Option<&str>,
    copies: &Path,
) -> String {
    let mut pinned = String::new();
    let mut listed = String::new();
    for one in held {
        let trusted = first_party(one);
        let _ = writeln!(listed, "    {trusted},");
        let _ = writeln!(
            pinned,
            "    Pinned {{ first_party: {trusted}, origin: {:?}, release: {:?}, revision: {:?}, fills: &{:?}, copy: {:?}, stage: {}, profile: {:?}, files: &[{}], keys: &[{}] }},",
            one.pin.origin,
            one.pin.release,
            one.pin.revision,
            one.pin.fills,
            one.copy,
            staged(one.pin.stage),
            one.pin.profile,
            carried(one, copies),
            keyed(&one.pin.id, &one.pin.key)
        );
    }
    format!(
        "/// Every first-party plugin the bundle pins, with the copy of its manifest.\n\
         pub const PINNED: &[Pinned] = &[\n{pinned}];\n\n\
         /// Every first-party plugin this build embeds, by id and manifest digest.\n\
         pub const FIRST_PARTY: &[FirstParty] = &[\n{listed}];\n\n\
         /// The image a fence runs, pinned by its digest, where the bundle pins one.\n\
         pub const FENCE: Option<&str> = {fence:?};\n\n\
         /// The image an egress runs, pinned by its digest, where the bundle pins one.\n\
         pub const EGRESS: Option<&str> = {egress:?};\n"
    )
}

/// Each of `keys` plugin `id`'s pin names, as the Rust that names it.
fn keyed(id: &str, keys: &[lemonfiber_bundle::Key]) -> String {
    let mut written = String::new();
    for key in keys {
        let signer = match key.signing() {
            Some(lemonfiber_bundle::Signing::Pem(pem)) => format!("Signer::Pem({pem:?})"),
            Some(lemonfiber_bundle::Signing::Identity {
                issuer,
                subject,
                repository,
            }) => format!(
                "Signer::Identity {{ issuer: {issuer:?}, subject: {subject:?}, repository: \
                 {repository:?} }}"
            ),
            None => {
                eprintln!(
                    "error: plugin {id} names a key for {} that is neither a PEM key nor an \
                     identity",
                    key.service
                );
                exit(1);
            }
        };
        let _ = write!(
            written,
            "Key {{ service: {:?}, signer: {signer} }}, ",
            key.service
        );
    }
    written
}

/// `stage` as the Rust that names it.
fn staged(stage: Option<lemonfiber_bundle::Stage>) -> &'static str {
    match stage {
        Some(lemonfiber_bundle::Stage::Assembled) => "Some(Stage::Assembled)",
        Some(lemonfiber_bundle::Stage::Installed) => "Some(Stage::Installed)",
        Some(lemonfiber_bundle::Stage::Offered) => "Some(Stage::Offered)",
        None => "None",
    }
}

/// Each file of the tree of a plugin installed through the plugin path, a part or an
/// offered plugin, as a path and its bytes included from its copy; nothing for one the
/// stack assembles.
fn carried(one: &lemonfiber_bundle::Held, copies: &Path) -> String {
    if one.pin.stage == Some(lemonfiber_bundle::Stage::Assembled) {
        return String::new();
    }
    let mut files = String::new();
    for path in one.tree.keys() {
        let at = copies.join(&one.pin.id).join(path);
        let _ = write!(
            files,
            "({path:?}, include_bytes!({:?})), ",
            at.display().to_string()
        );
    }
    files
}
