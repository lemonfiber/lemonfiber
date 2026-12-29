//! The stack this repository carries, written where a test can change it.
//!
//! Its manifest is the stack the bundle declares, written apart as a root and a file
//! per service as a stack directory holds it, and so without the secrets an assembled
//! part declares, which a stack directory's service holds none of. A test that wants
//! its own copy writes the files, and one that wants a service gone writes the stack
//! without that service and without every link that named it — a stack that drops a
//! service drops what reached it, and one that kept those links would be refused for
//! naming a service it no longer declares.

use std::path::Path;

use lemonfiber_manifest::assembly::{split, ROOT, SERVICES};
use toml::{Table, Value};

/// Every service the carried stack's `library` form runs.
pub const LIBRARY: [&str; 9] = [
    "jellyfin",
    "door",
    "seerr",
    "request-gate",
    "decline",
    "calibre-web-automated",
    "audiobookshelf",
    "navidrome",
    "caddy",
];

/// The carried stack's service `id` as its manifest pins it, or nothing where the
/// stack does not declare it.
#[must_use]
pub fn pinned(id: &str) -> Option<lemonfiber_manifest::Service> {
    lemonfiber_manifest::Manifest::from_toml(lemonfiber_bundled::STACK)
        .ok()?
        .services
        .into_iter()
        .find(|service| service.id == id)
}

/// The carried stack as a stack directory holds it: each service without the
/// `[[secret]]` its part declares and without every variable naming one.
#[must_use]
pub fn carried() -> Table {
    let mut stack: Table = toml::from_str(lemonfiber_bundled::STACK).unwrap_or_default();
    each_service(&mut stack, |service| {
        service.remove("secret");
        if let Some(env) = service.get_mut("env").and_then(Value::as_table_mut) {
            env.retain(|_, value| value.get("secret").is_none());
        }
    });
    stack
}

/// The carried stack's manifest files written into `into`, which is made if it is not
/// there.
pub fn manifest_into(into: &Path) {
    written_apart(into, &toml::to_string(&carried()).unwrap_or_default());
}

/// The carried stack written into `into` as a stack directory holds it: its manifest
/// without the secrets an assembled part declares, and every file carried beside it.
pub fn directory_into(into: &Path) {
    manifest_into(into);
    copied(Path::new(lemonfiber_bundled::CARRIED_AT), into);
}

/// The carried stack as a stack directory holds it, written once into a directory held
/// for the whole run, for the tests that read it and write nothing beside it.
#[must_use]
pub fn on_disk() -> &'static Path {
    static WRITTEN: std::sync::LazyLock<crate::scratch::Scratch> = std::sync::LazyLock::new(|| {
        let into = crate::scratch::Scratch::new("carried-stack");
        directory_into(&into);
        into
    });
    WRITTEN.path()
}

/// Copy the file or the tree at `from` to `to`, links left behind.
fn copied(from: &Path, to: &Path) {
    let kind = std::fs::symlink_metadata(from).map(|found| found.file_type());
    if kind.as_ref().is_ok_and(std::fs::FileType::is_dir) {
        let _ = std::fs::create_dir_all(to);
        for entry in std::fs::read_dir(from).into_iter().flatten().flatten() {
            copied(&entry.path(), &to.join(entry.file_name()));
        }
    } else if kind.is_ok_and(|kind| kind.is_file()) {
        let _ = std::fs::copy(from, to);
    }
}

/// The carried stack's manifest written into `into` without `service`.
pub fn manifest_without(into: &Path, service: &str) {
    written_apart(into, &without(&[service]));
}

/// The carried stack's manifest written into `into` without each of `services`, and with
/// no service declaring egress.
pub fn manifest_unegressed_without(into: &Path, services: &[&str]) {
    let mut stack = carried();
    each_service(&mut stack, |service| {
        service.remove("egress");
    });
    written_apart(into, &leaving_out(stack, services));
}

/// The carried stack written into `into` as [`directory_into`] writes it, without each
/// of `services`.
pub fn directory_without(into: &Path, services: &[&str]) {
    directory_into(into);
    written_apart(into, &without(services));
}

/// The carried stack's manifest without each of `services` and every link naming one.
#[must_use]
pub fn without(services: &[&str]) -> String {
    leaving_out(carried(), services)
}

/// The stack this build assembles, its manifest as compiled in, secrets and all, without
/// each of `services` and every link naming one.
#[must_use]
pub fn assembled_without(services: &[&str]) -> String {
    leaving_out(
        toml::from_str(lemonfiber_bundled::STACK).unwrap_or_default(),
        services,
    )
}

/// The stack this build assembles, its manifest as compiled in, with no service declaring
/// an exporter.
#[must_use]
pub fn unmetered() -> String {
    let mut stack: Table = toml::from_str(lemonfiber_bundled::STACK).unwrap_or_default();
    each_service(&mut stack, |service| {
        service.remove("metrics");
    });
    toml::to_string(&stack).unwrap_or_default()
}

/// Hand each service of `stack` to `changed`.
fn each_service(stack: &mut Table, changed: impl FnMut(&mut Table)) {
    stack
        .get_mut("service")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
        .filter_map(Value::as_table_mut)
        .for_each(changed);
}

/// `stack` without each of `services` and every link naming one.
fn leaving_out(mut stack: Table, services: &[&str]) -> String {
    for service in services {
        let named = Value::String((*service).to_owned());
        dropped(&mut stack, "service", |row| row.get("id") == Some(&named));
        dropped(&mut stack, "wiring", |row| {
            row.as_table()
                .is_some_and(|row| row.values().any(|value| *value == named))
        });
    }
    toml::to_string(&stack).unwrap_or_default()
}

/// `stack` without each row of its list `list` that is `gone`.
fn dropped(stack: &mut Table, list: &str, gone: impl Fn(&Value) -> bool) {
    stack
        .get_mut(list)
        .and_then(Value::as_array_mut)
        .into_iter()
        .for_each(|rows| rows.retain(|row| !gone(row)));
}

/// The manifest `text` written into `into` as a root and a file per service, with no
/// service file beside them that it does not include.
fn written_apart(into: &Path, text: &str) {
    let (root, services) = split(text).unwrap_or_default();
    let _ = std::fs::remove_dir_all(into.join(SERVICES));
    let _ = std::fs::create_dir_all(into.join(SERVICES));
    let _ = std::fs::write(into.join(ROOT), root);
    for (file, text) in services {
        let _ = std::fs::write(into.join(SERVICES).join(file), text);
    }
}

/// A manifest written as one text, laid out the way a stack is written: each
/// `[[service]]` moved into a file of its own and named by `include`, in order.
///
/// For tests that state a whole manifest in one string. A service with no `id` line
/// is filed by its position, and the refusal it earns is then about that file.
pub fn manifest_written(into: &Path, text: &str) {
    let _ = std::fs::create_dir_all(into.join(SERVICES));
    let mut root = String::new();
    let mut services: Vec<String> = Vec::new();
    let mut inside = false;
    for line in text.split_inclusive('\n') {
        let header = line.trim_start();
        if header.starts_with("[[service]]") {
            services.push(String::new());
            inside = true;
        } else if header.starts_with('[')
            && !header.starts_with("[service.")
            && !header.starts_with("[[service.")
        {
            inside = false;
        }
        match services.last_mut() {
            Some(service) if inside => service.push_str(line),
            _ => root.push_str(line),
        }
    }
    let mut include = Vec::new();
    for (at, service) in services.iter().enumerate() {
        let id = service
            .lines()
            .find_map(|line| {
                line.trim()
                    .strip_prefix("id")?
                    .trim()
                    .strip_prefix('=')?
                    .trim()
                    .strip_prefix('"')?
                    .split('"')
                    .next()
            })
            .map_or_else(|| format!("service-{at}"), str::to_owned);
        let _ = std::fs::write(into.join(SERVICES).join(format!("{id}.toml")), service);
        include.push(format!("\"{SERVICES}/{id}.toml\""));
    }
    let listed = if include.is_empty() {
        String::new()
    } else {
        format!("include = [{}]\n", include.join(", "))
    };
    let _ = std::fs::write(into.join(ROOT), format!("{listed}{root}"));
}

#[cfg(test)]
mod tests;
