//! The rules a bundle and its copies keep, each broken one named by where it is.

use std::collections::{BTreeMap, BTreeSet};

use crate::copies::Copy;
use crate::{
    hex, parts, Bundle, Image, Pin, DIGEST_PREFIX, EGRESS_IMAGE, EXTENSION, FENCE_IMAGE, SCHEMAS,
};

/// What an https origin starts with.
const SECURE: &str = "https://";

/// How many hexadecimal digits a full commit is written in.
const REVISION_DIGITS: usize = 40;

/// How many hexadecimal digits a SHA-256 is written in.
const DIGEST_DIGITS: usize = 64;

/// What the tag of an image a commit on `main` published starts with.
const COMMIT_IMAGE: &str = "main-";

/// How many hexadecimal digits of its commit that tag holds.
const COMMIT_IMAGE_DIGITS: usize = 12;

/// How many numbers a release is written in.
const RELEASE_PARTS: usize = 3;

/// The table each part's pin is written in.
const PARTS: &str = "plugin";

/// The table each offered plugin's pin is written in.
const OFFERED_TABLE: &str = "offered";

/// The fields every `[[plugin]]` names, whatever the schema.
const PINNED: [&str; 5] = ["id", "origin", "revision", "manifest", "fills"];

/// The fields every `[[offered]]` names.
const OFFERED: [&str; 7] = [
    "id",
    "origin",
    "revision",
    "manifest",
    "tree",
    "profile",
    "last_release",
];

/// The fields of a part's pin no `[[offered]]` names: it fills nothing until the operator
/// chooses it, and nothing installs it until the operator asks.
const UNOFFERED: [&str; 2] = ["fills", "stage"];

/// Each field a pin of the bundle file's `table` leaves out that its table requires, and
/// each an `[[offered]]` names that no offered plugin may, named with the plugin, or with
/// its place where it names no id.
pub(crate) fn unpinned(table: &toml::Table) -> Vec<String> {
    let mut unpinned = missing(table, PARTS, &PINNED);
    unpinned.extend(missing(table, OFFERED_TABLE, &OFFERED));
    unpinned.extend(entries(table, OFFERED_TABLE).flat_map(|(named, offered)| {
        UNOFFERED
            .into_iter()
            .filter(|field| offered.get(field).is_some())
            .map(move |field| {
                format!(
                    "{named}.{field} is declared, which no plugin the stack does not ship names"
                )
            })
    }));
    unpinned
}

/// Each of `required` an entry of `table`'s array `key` leaves out.
fn missing(table: &toml::Table, key: &str, required: &'static [&'static str]) -> Vec<String> {
    entries(table, key)
        .flat_map(|(named, entry)| {
            required
                .iter()
                .filter(|field| entry.get(**field).is_none())
                .map(move |field| format!("{named}.{field} is missing, which every pin names"))
        })
        .collect()
}

/// Each entry of `table`'s array `key`, named by its id, or by its place where it names
/// none.
fn entries<'a>(
    table: &'a toml::Table,
    key: &'a str,
) -> impl Iterator<Item = (String, &'a toml::Value)> + 'a {
    table
        .get(key)
        .and_then(toml::Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .enumerate()
        .map(move |(at, entry)| {
            let named = entry.get("id").and_then(toml::Value::as_str).map_or_else(
                || format!("[[{key}]] {}", at + 1),
                |id| format!("{key} {id}"),
            );
            (named, entry)
        })
}

/// Every rule `bundle` and the `copies` beside it break.
pub(crate) fn broken(bundle: &Bundle, copies: &BTreeMap<String, Copy>) -> Vec<String> {
    let mut broken = Vec::new();
    if !SCHEMAS.contains(&bundle.schema) {
        let [one, two] = SCHEMAS;
        broken.push(format!(
            "schema {} is not {one} or {two}, the ones this build reads",
            bundle.schema
        ));
        return broken;
    }
    let offered: Vec<Pin> = bundle.offered.iter().map(crate::Offered::pin).collect();
    for (table, pins) in [(PARTS, &bundle.plugin), (OFFERED_TABLE, &offered)] {
        for (before, after) in pins.iter().zip(pins.iter().skip(1)) {
            if before.id >= after.id {
                broken.push(format!(
                    "{table} {} comes after {}: each table is ordered by id and names a plugin \
                     once",
                    after.id, before.id
                ));
            }
        }
    }
    for both in offered
        .iter()
        .filter(|one| bundle.plugin.iter().any(|part| part.id == one.id))
    {
        broken.push(format!(
            "plugin {} is pinned both as a part and as offered, and is one or the other",
            both.id
        ));
    }
    let pins = bundle.pins();
    for pin in &pins {
        pinned(pin, &mut broken);
    }
    let named: BTreeSet<&str> = pins.iter().map(|pin| pin.id.as_str()).collect();
    for (_, unpinned) in copies.iter().filter(|(id, _)| !named.contains(id.as_str())) {
        broken.push(format!(
            "{} is a copy the bundle pins no plugin for",
            unpinned.name
        ));
    }
    for (table, pinned, published) in [
        ("fence", &bundle.fence, FENCE_IMAGE),
        ("egress", &bundle.egress, EGRESS_IMAGE),
    ] {
        if let Some(pinned) = pinned {
            held(table, pinned, published, bundle.schema, &mut broken);
        }
    }
    if bundle.schema == 1 {
        first(bundle, copies, &mut broken);
    } else {
        parts::broken(bundle, copies, &mut broken);
    }
    broken
}

/// What the pin of an image no plugin declares, `[table]`, breaks: being at schema 1, an
/// image published anywhere but `published`, a tag that is neither a release nor a commit
/// image, or a digest that is not one.
fn held(table: &str, pinned: &Image, published: &str, schema: u32, broken: &mut Vec<String>) {
    if schema == 1 {
        broken.push(format!("[{table}] is declared at schema 1, which has none"));
    }
    if pinned.image != published {
        broken.push(format!(
            "{table}.image is {}, and the {table} is published as {published}",
            pinned.image
        ));
    }
    if !is_release(&pinned.tag) && !is_commit_image(&pinned.tag) {
        broken.push(format!(
            "{table}.tag {} is not a release the train tags, without its v, nor {COMMIT_IMAGE}<{COMMIT_IMAGE_DIGITS} lowercase hex>",
            pinned.tag
        ));
    }
    if !is_digest(&pinned.digest) {
        broken.push(format!(
            "{table}.digest is not written {DIGEST_PREFIX}<{DIGEST_DIGITS} lowercase hex>"
        ));
    }
}

/// What a schema 1 bundle breaks: a stack table, or a field only schema 2 has, or a
/// copy that is not its pinned manifest.
fn first(bundle: &Bundle, copies: &BTreeMap<String, Copy>, broken: &mut Vec<String>) {
    for (table, declared) in [
        ("profile", bundle.profile.len()),
        ("form", bundle.form.len()),
        ("wiring", bundle.wiring.len()),
        ("removed", bundle.removed.len()),
        (OFFERED_TABLE, bundle.offered.len()),
    ] {
        if declared > 0 {
            broken.push(format!(
                "[[{table}]] is declared at schema 1, which has none"
            ));
        }
    }
    for pin in &bundle.plugin {
        let id = &pin.id;
        if pin.release.is_none() {
            broken.push(format!(
                "plugin {id}.release is missing, which schema 1 requires"
            ));
        }
        for (field, given) in [
            ("tree", pin.tree.is_some()),
            ("stage", pin.stage.is_some()),
            ("profile", pin.profile.is_some()),
            ("last_release", pin.last_release.is_some()),
        ] {
            if given {
                broken.push(format!(
                    "plugin {id}.{field} is declared at schema 1, which has none"
                ));
            }
        }
        match copies.get(id).and_then(|copy| copy.manifest.as_deref()) {
            None => broken.push(format!("plugin {id} has no copy at {id}{EXTENSION}")),
            Some(manifest) => manifested(pin, manifest, &format!("{id}{EXTENSION}"), broken),
        }
    }
}

/// Every rule `pin`'s own fields break, whatever the schema.
fn pinned(pin: &Pin, broken: &mut Vec<String>) {
    let id = &pin.id;
    if !is_id(id) {
        broken.push(format!(
            "plugin {id:?} is not an id: a lowercase letter, then lowercase letters and digits, \
             in words joined by single hyphens"
        ));
    }
    if !pin.origin.starts_with(SECURE) || pin.origin.contains(char::is_whitespace) {
        broken.push(format!("plugin {id}.origin is not an https URL"));
    }
    if let Some(release) = &pin.release {
        if !is_release(release) {
            broken.push(format!(
                "plugin {id}.release {release:?} is not a version, three numbers without a v"
            ));
        }
    }
    if !is_hex(&pin.revision, REVISION_DIGITS) {
        broken.push(format!(
            "plugin {id}.revision is not a full commit, {REVISION_DIGITS} lowercase hex digits"
        ));
    }
    for (field, digest) in [
        ("manifest", Some(&pin.manifest)),
        ("tree", pin.tree.as_ref()),
    ] {
        if digest.is_some_and(|digest| !is_digest(digest)) {
            broken.push(format!(
                "plugin {id}.{field} is not written {DIGEST_PREFIX}<{DIGEST_DIGITS} lowercase hex>"
            ));
        }
    }
    for (at, key) in pin.key.iter().enumerate() {
        keyed(id, at + 1, key, broken);
    }
    let mut seen = BTreeSet::new();
    for capability in &pin.fills {
        if capability.trim().is_empty() || !seen.insert(capability) {
            broken.push(format!(
                "plugin {id}.fills names {capability:?} empty or twice"
            ));
        }
    }
}

/// Every rule the `number`th key of plugin `id`'s pin breaks: naming no service, or being
/// neither a PEM key alone nor an https issuer, a subject and an https source repository
/// written as a certificate writes it.
fn keyed(id: &str, number: usize, key: &crate::Key, broken: &mut Vec<String>) {
    let at = format!("plugin {id}.key {number}");
    if !is_id(&key.service) {
        broken.push(format!("{at} names no service by its id"));
    }
    match key.signing() {
        Some(crate::Signing::Pem(pem)) if pem.contains("-----BEGIN PUBLIC KEY-----") => {}
        Some(crate::Signing::Identity {
            issuer,
            subject,
            repository,
        }) if issuer.starts_with(SECURE)
            && !subject.trim().is_empty()
            && is_repository(repository) => {}
        _ => broken.push(format!(
            "{at} is neither a PEM public key alone nor an https issuer, a subject and an \
             https repository"
        )),
    }
}

/// Whether `text` is an https repository address as a Fulcio certificate writes one: a host
/// and a path, with no trailing slash, no `.git`, no query and no space.
fn is_repository(text: &str) -> bool {
    text.strip_prefix(SECURE)
        .and_then(|rest| rest.split_once('/'))
        .is_some_and(|(host, path)| {
            !host.is_empty()
                && !path.is_empty()
                && !path.ends_with('/')
                && !std::path::Path::new(path)
                    .extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("git"))
                && !text.contains(['?', '#'])
                && !text.contains(char::is_whitespace)
        })
}

/// Every rule a copy's manifest at `at` breaks against `pin`.
pub(crate) fn manifested(pin: &Pin, manifest: &str, at: &str, broken: &mut Vec<String>) {
    let id = &pin.id;
    if pin.manifest.strip_prefix(DIGEST_PREFIX) != Some(hex(manifest.as_bytes()).as_str()) {
        broken.push(format!(
            "{at} does not match plugin {id}.manifest: the copy is not the pinned manifest"
        ));
    }
    let table = toml::from_str::<toml::Table>(manifest).ok();
    let names = table
        .as_ref()
        .and_then(|table| table.get("plugin")?.get("id")?.as_str());
    if names != Some(id.as_str()) {
        broken.push(format!("{at} is not the manifest of plugin {id}"));
    }
    let services: BTreeSet<&str> = table
        .as_ref()
        .and_then(|table| table.get("service")?.as_array())
        .into_iter()
        .flatten()
        .filter_map(|service| service.get("id")?.as_str())
        .collect();
    for key in pin
        .key
        .iter()
        .filter(|key| !services.contains(key.service.as_str()))
    {
        broken.push(format!(
            "plugin {id} names a key for service {}, which {at} does not declare",
            key.service
        ));
    }
}

/// Whether `text` is a plugin id: lowercase words of letters and digits, the first
/// opening with a letter, joined by single hyphens.
pub(crate) fn is_id(text: &str) -> bool {
    text.starts_with(|first: char| first.is_ascii_lowercase())
        && text.split('-').all(|word| {
            !word.is_empty()
                && word
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        })
}

/// Whether `text` is a release: three numbers, dot-separated, none with a leading zero.
fn is_release(text: &str) -> bool {
    let parts: Vec<&str> = text.split('.').collect();
    parts.len() == RELEASE_PARTS
        && parts.iter().all(|part| {
            !part.is_empty()
                && part.chars().all(|c| c.is_ascii_digit())
                && (*part == "0" || !part.starts_with('0'))
        })
}

/// Whether `text` is the tag a commit on `main` publishes an image under.
fn is_commit_image(text: &str) -> bool {
    text.strip_prefix(COMMIT_IMAGE)
        .is_some_and(|commit| is_hex(commit, COMMIT_IMAGE_DIGITS))
}

/// Whether `text` is written `sha256:<64 lowercase hex>`.
fn is_digest(text: &str) -> bool {
    text.strip_prefix(DIGEST_PREFIX)
        .is_some_and(|digest| is_hex(digest, DIGEST_DIGITS))
}

/// Whether `text` is `digits` lowercase hexadecimal digits.
fn is_hex(text: &str, digits: usize) -> bool {
    text.len() == digits
        && text
            .chars()
            .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
}
