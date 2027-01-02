//! Files a service keeps in a volume the engine named itself, on the engine itself. A start and
//! an update of a stack the last release set up leave them where the service finds them, and so
//! does a stack taken down and started again; an
//! update of the service whose version mounts a directory there brings them along, from a
//! container that runs and from one that is gone; and a removal leaves them in the service's
//! own tree. The volume keeps every one of them each time.

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::core::{Core, Ran};
use super::guarding::docker;
use super::{container, step};

/// The service, in an image that declares a volume and answers over HTTP.
const SHELF: &str = "shelf";

/// The image.
pub(super) const IMAGE: &str = "docker.io/library/registry";

/// The index the image is pinned to.
pub(super) const DIGEST: &str =
    "sha256:a3d8aaa63ed8681a604f1dea0aa03f100d5895b6a58ace528858a7b332415373";

/// Where the image declares its volume.
const KEPT_AT: &str = "/var/lib/registry";

/// Where a volume or a directory is in a container that fills or reads it.
const HELD_AT: &str = "/held";

/// The port the service is published on, which no service of the stack publishes.
const PORT: u16 = 39402;

/// Fill what is at [`HELD_AT`]: directories, a file of somebody else's with two names, one
/// larger than a gigabyte, one nobody may open in a directory only its owner is let into, and a
/// link that leads out.
const FILLED: &str = "mkdir -p /held/Author/Title \
    && echo 'a book' > /held/Author/Title/a.epub \
    && chown -R 1234:2345 /held/Author && chmod 640 /held/Author/Title/a.epub \
    && ln /held/Author/Title/a.epub /held/Author/again.epub \
    && dd if=/dev/urandom of=/held/large bs=1048576 count=1100 2>/dev/null \
    && mkdir /held/shut && echo 'sealed' > /held/shut/sealed && chmod 000 /held/shut/sealed \
    && chown -R 4321:4321 /held/shut && chmod 700 /held/shut \
    && ln -s /etc/passwd /held/away";

/// Say of each directory and file beneath [`HELD_AT`] whose it is, its mode, and what it holds.
const TOLD: &str = "cd /held && find . -type d -exec stat -c '%n %u:%g %a' {} + | sort \
    && find . -type f -exec stat -c '%n %u:%g %a %s' {} + | sort \
    && find . -type f -exec sha256sum {} + | sort";

/// How many files [`FILLED`] writes, each name counted.
const FILES: u64 = 4;

/// Run `script` in a container of the image with `held` at [`HELD_AT`], mounted as `how` says.
fn with(held: &str, how: &str, script: &str) -> Result<String, String> {
    let mounted = format!("{held}:{HELD_AT}{how}");
    let image = format!("{IMAGE}@{DIGEST}");
    docker(&[
        "run",
        "--rm",
        "--volume",
        &mounted,
        "--entrypoint",
        "sh",
        &image,
        "-c",
        script,
    ])
}

/// What `held`, a volume or a directory, holds, only read.
fn holds(held: &str) -> Result<String, String> {
    with(held, ":ro", TOLD)
}

/// What the engine mounts at [`KEPT_AT`] in the container of the service: what kind it is, and
/// the volume's name or the directory.
fn mounted() -> Option<(String, String)> {
    let format = "{{json .Mounts}}";
    let mounts = docker(&["inspect", "--format", format, &container(SHELF)]).ok()?;
    let mounts: Vec<Value> = serde_json::from_str(&mounts).ok()?;
    let one = mounts
        .iter()
        .find(|one| one.get("Destination").and_then(Value::as_str) == Some(KEPT_AT))?;
    let text = |field: &str| one.get(field)?.as_str().map(str::to_owned);
    let kind = text("Type")?;
    let named = if kind == "volume" { "Name" } else { "Source" };
    Some((kind, text(named)?))
}

/// A volume the engine named, and what was put in it.
pub(super) struct Filled {
    volume: String,
    held: String,
}

impl Filled {
    /// The volume of the service's container, filled.
    ///
    /// # Panics
    ///
    /// Where it has none, or it cannot be filled.
    fn now() -> Self {
        let (kind, volume) = mounted().unwrap_or_default();
        assert!(
            kind == "volume" && volume.len() == 64,
            "the container has no volume the engine named: {kind} {volume}"
        );
        let wrote = with(&volume, "", FILLED);
        assert!(wrote.is_ok(), "{wrote:?}");
        let held = holds(&volume);
        assert!(held.is_ok(), "{held:?}");
        Self {
            volume,
            held: held.unwrap_or_default(),
        }
    }

    /// Hold the service's container to having the volume still, after `what`.
    ///
    /// # Panics
    ///
    /// Where it has another, or the volume holds something else.
    pub(super) fn is_in_use(&self, what: &str) {
        let expected = Some(("volume".to_owned(), self.volume.clone()));
        assert_eq!(mounted(), expected, "what the service runs on after {what}");
        assert_eq!(holds(&self.volume).as_ref(), Ok(&self.held), "{what}");
    }

    /// Hold `ran` to having carried it into a directory beneath `tree` whole, with nothing left
    /// beside that and the volume as it was; the directory.
    ///
    /// # Panics
    ///
    /// Where it did not.
    fn came_along(&self, ran: &Ran, tree: &Path) -> String {
        let said = carried(ran);
        assert!(
            matches!(said.as_slice(), [(from, _, FILES)] if *from == self.volume),
            "{said:?}\n{}",
            ran.printed
        );
        let to = said.into_iter().map(|(_, to, _)| to).next();
        let to = to.unwrap_or_default();
        assert!(Path::new(&to).starts_with(tree), "{to}");
        assert_eq!(holds(&to).as_ref(), Ok(&self.held), "what came along");
        assert_eq!(holds(&self.volume).as_ref(), Ok(&self.held), "the volume");
        let linked = with(&to, ":ro", "test ! -L /held/away");
        assert!(linked.is_ok(), "the link came along: {linked:?}");
        let beside = std::fs::read_dir(tree).into_iter().flatten().flatten();
        let left: Vec<String> = beside
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.contains(".arriving"))
            .collect();
        assert!(left.is_empty(), "{left:?}");
        to
    }
}

/// The plugin at `version` beneath `root`, mounting a directory at [`KEPT_AT`] where `mounts`.
fn written(root: &Path, version: &str, mounts: bool) -> Result<PathBuf, String> {
    let mount = if mounts {
        format!("[[service.mount]]\nfrom = \"library\"\nto = \"{KEPT_AT}\"\n")
    } else {
        String::new()
    };
    let manifest = format!(
        r#"schema_version = 1

[plugin]
id          = "{SHELF}"
name        = "Shelf"
version     = "{version}"
description = "Keeps what it is given"
without_it  = "Nothing is kept"
upstream    = "https://example.invalid"
license     = "MIT"
forms       = ["library"]

[[service]]
id          = "{SHELF}"
name        = "Shelf"
image       = "{IMAGE}"
digest      = "{DIGEST}"
tag         = "2.8.3"
port        = {PORT}
bind        = "loopback"
listens     = 5000
health      = {{ kind = "http", path = "/", timeout_s = 60 }}
criticality = "optional"
config_path = "/config"

{mount}
[[proof]]
id      = "{SHELF}.answers"
title   = "It answers"
why     = "One that does not keeps nothing"
request = {{ method = "GET", path = "/v2/" }}
expect  = {{ status = 200, body_starts_with = "{{}}" }}
"#
    );
    let tree = root.join(format!("{SHELF}-{version}"));
    std::fs::create_dir_all(&tree).map_err(|why| why.to_string())?;
    std::fs::write(tree.join("plugin.toml"), manifest).map_err(|why| why.to_string())?;
    Ok(tree)
}

/// What `ran` says it carried over: each volume, the directory, and how many files.
fn carried(ran: &Ran) -> Vec<(String, String, u64)> {
    let mut found = Vec::new();
    let mut within = vec![&ran.said];
    while let Some(value) = within.pop() {
        if let Some(listed) = value
            .pointer("/carried_over/carried")
            .and_then(Value::as_array)
        {
            found.extend(listed.iter().map(|one| {
                let text = |field: &str| {
                    let said = one.get(field).and_then(Value::as_str);
                    said.unwrap_or_default().to_owned()
                };
                let files = one.get("files").and_then(Value::as_u64);
                (text("volume"), text("to"), files.unwrap_or_default())
            }));
        }
        match value {
            Value::Array(listed) => within.extend(listed),
            Value::Object(fields) => within.extend(fields.values()),
            _ => {}
        }
    }
    found
}

/// Have `core` install the version that mounts nothing, from a tree beneath `root`, and fill
/// the volume of its container.
///
/// # Panics
///
/// Where it does not install, or there is no volume to fill.
pub(super) fn filled(core: &Core, root: &Path) -> Filled {
    let bare = written(root, "1.0.0", false);
    assert!(bare.is_ok(), "{bare:?}");
    let bare = bare.unwrap_or_default().display().to_string();
    step(&core.approved(&["plugin", "install", &bare]), "install");
    Filled::now()
}

/// Hold an update of the service to bringing along what `had` of a stack of `core`, whose
/// project is in `stack`; then the same of one taken down, and of a removal.
///
/// # Panics
///
/// At the first step that does not come to what it should, naming it and what was said.
pub(super) fn comes_along(
    core: &Core,
    root: &Path,
    (stack, forms): (&Path, &[&str]),
    had: &Filled,
) {
    let mounting = written(root, "1.1.0", true);
    assert!(mounting.is_ok(), "{mounting:?}");
    let mounting = mounting.unwrap_or_default().display().to_string();
    let tree = stack.join("mounts").join(SHELF);
    let updated = || {
        let ran = core.approved(&["plugin", "update", SHELF, &mounting]);
        step(&ran, "update");
        ran
    };
    let removed = || {
        let ran = core.approved(&["plugin", "remove", SHELF]);
        step(&ran, "removal");
        ran
    };

    let library = had.came_along(&updated(), &tree);
    let runs_on = Some(("bind".to_owned(), library.clone()));
    assert_eq!(mounted(), runs_on, "what the new version runs on");
    assert!(carried(&removed()).is_empty(), "nothing was in a volume");
    assert_eq!(holds(&library).as_ref(), Ok(&had.held), "after its removal");
    let cleared = with(&tree.display().to_string(), "", "rm -rf /held/library");
    assert!(cleared.is_ok(), "{cleared:?}");

    let had = filled(core, root);
    let up: Vec<&str> = std::iter::once("up").chain(forms.iter().copied()).collect();
    step(&core.run(&["down"], ""), "down");
    had.is_in_use("a stack taken down");
    step(&core.approved_installs(&up), "up after down");
    had.is_in_use("a stack taken down and started");
    let gone = docker(&["rm", "--force", &container(SHELF)]);
    assert!(gone.is_ok(), "{gone:?}");
    had.came_along(&updated(), &tree);
    removed();
    step(&core.approved_installs(&up), "up again");

    let had = filled(core, root);
    let left = had.came_along(&removed(), &tree);
    assert_eq!(Path::new(&left), tree.join("var/lib/registry"));
}
