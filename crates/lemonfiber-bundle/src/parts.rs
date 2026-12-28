//! What a schema 2 bundle and its copies keep: each part's tree and declaration, and
//! the stack's own tables naming only what the pinned parts declare.

use std::collections::{BTreeMap, BTreeSet};

use lemonfiber_manifest::container::Shape;
use lemonfiber_manifest::Date;
use toml::Value;

use crate::assembly::STACK_TABLES;
use crate::copies::Copy;
use crate::rules::{is_id, manifested};
use crate::tree::{self, CONFIG, RECORDINGS};
use crate::{Bundle, Pin, Stage, MANIFEST};

/// How many starting files one service may ship.
const MOST_FILES: usize = 64;

/// How many bytes one service's starting files may weigh in all.
const MOST_BYTES: usize = 1024 * 1024;

/// Each capability a service reaches the core for, with the major of its contract: one over
/// whose `events` it tells the core what happened, and drawing what the core's store holds.
pub const REACHING_THE_CORE: [(&str, u32); 3] = [
    ("library.curate", 1),
    ("media.serve", 1),
    ("metrics.render", 1),
];

/// The capability of [`REACHING_THE_CORE`] whose filler's upstream reaches the core itself.
const RENDERING: &str = "metrics.render";

/// What of a fence a service's manifest has it run behind.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Fence {
    /// None.
    #[default]
    None,
    /// The one it declares itself behind with `fenced`.
    Declared,
    /// One it is given for running inside the stack, or for publishing while confined.
    Given,
}

/// One service of a part, as its manifest declares it.
#[derive(Debug, Default)]
pub(crate) struct Declared {
    pub(crate) id: String,
    fence: Fence,
    fronts: Option<String>,
    renders: bool,
    egress: bool,
    provides: Vec<String>,
    speaks: Vec<String>,
    replaces: Option<String>,
    reaches: Option<String>,
    asks_for: Option<String>,
}

/// One ask of a part: the capability, the asking service where named, and whether it
/// reaches every filler.
#[derive(Debug)]
struct Asked {
    capability: String,
    service: Option<String>,
    each: bool,
}

/// What the bundle reads of a part's manifest.
#[derive(Debug, Default)]
pub(crate) struct Part {
    pub(crate) services: Vec<Declared>,
    asks: Vec<Asked>,
    forms: Vec<String>,
    pub(crate) fixtures: Vec<String>,
    tables: Vec<&'static str>,
}

/// Every rule a schema 2 `bundle` and its `copies` break, added to `broken`.
pub(crate) fn broken(bundle: &Bundle, copies: &BTreeMap<String, Copy>, broken: &mut Vec<String>) {
    let pins = bundle.pins();
    let mut parts = BTreeMap::new();
    let mut offered = BTreeMap::new();
    for pin in &pins {
        let Some(part) = copied(pin, copies.get(&pin.id), broken) else {
            continue;
        };
        staged(pin, &part, bundle, broken);
        if pin.stage == Some(Stage::Offered) {
            offered.insert(pin.id.as_str(), part);
        } else {
            parts.insert(pin.id.as_str(), part);
        }
    }
    tables(bundle, &parts, broken);
    if bundle.fence.is_none() {
        for (id, part) in parts.iter().chain(&offered) {
            for service in &part.services {
                let needs = if service.fence == Fence::Declared {
                    "is fenced"
                } else if service.renders {
                    "takes render, whose group the fence reads"
                } else {
                    continue;
                };
                broken.push(format!(
                    "plugin {id}'s service {} {needs}, and the bundle pins no [fence] image",
                    service.id
                ));
            }
        }
    }
    if bundle.egress.is_none() {
        for (id, part) in parts.iter().chain(&offered) {
            for service in part.services.iter().filter(|service| service.egress) {
                broken.push(format!(
                    "plugin {id}'s service {} declares egress, and the bundle pins no [egress] image",
                    service.id
                ));
            }
        }
    }
}

/// The part `pin`'s copy declares, where it holds a manifest, with every rule its tree
/// breaks added to `broken`.
fn copied(pin: &Pin, copy: Option<&Copy>, broken: &mut Vec<String>) -> Option<Part> {
    let id = &pin.id;
    let Some(copy) = copy else {
        broken.push(format!("plugin {id} has no copy at {id}/"));
        return None;
    };
    for link in &copy.links {
        broken.push(format!(
            "{id}/{link} is a symbolic link, which no copy may hold"
        ));
    }
    let mut folded = BTreeMap::new();
    for path in copy
        .manifest
        .iter()
        .map(|_| MANIFEST)
        .chain(copy.files.keys().map(String::as_str))
    {
        if let Some(earlier) = folded.insert(path.to_lowercase(), path) {
            broken.push(format!(
                "{id}/{earlier} and {id}/{path} differ only in case, which one file holds where \
                 case is not told apart"
            ));
        }
    }
    let Some(manifest) = &copy.manifest else {
        broken.push(format!("plugin {id} has no {id}/{MANIFEST}"));
        return None;
    };
    manifested(pin, manifest, &format!("{id}/{MANIFEST}"), broken);
    let part = declared(manifest);
    for table in &part.tables {
        broken.push(format!(
            "{id}/{MANIFEST} declares [[{table}]], which only the bundle declares"
        ));
    }
    let services: Vec<String> = part.services.iter().map(|one| one.id.clone()).collect();
    for path in copy.files.keys() {
        if !tree::holds(path, &services, &part.fixtures) {
            broken.push(format!("{id}/{path} is not part of plugin {id}'s tree"));
        }
    }
    for service in &services {
        let starting: Vec<&Vec<u8>> = copy
            .files
            .iter()
            .filter(|(path, _)| path.starts_with(&format!("{CONFIG}/{service}/")))
            .map(|(_, bytes)| bytes)
            .collect();
        let weight: usize = starting.iter().map(|bytes| bytes.len()).sum();
        if starting.len() > MOST_FILES || weight > MOST_BYTES {
            broken.push(format!(
                "plugin {id} service {service} ships {} starting files of {weight} bytes, past \
                 {MOST_FILES} files or {MOST_BYTES} bytes",
                starting.len()
            ));
        }
    }
    let digest = tree::digest(manifest, &copy.files);
    if pin.tree.as_deref().is_some_and(|pinned| pinned != digest) {
        broken.push(format!(
            "{id}/ does not match plugin {id}.tree: the copy is not the pinned tree"
        ));
    }
    Some(part)
}

/// Every rule a part breaks against its pin's stage, profile and forms, and the fields
/// schema 2 requires of a pin.
fn staged(pin: &Pin, part: &Part, bundle: &Bundle, broken: &mut Vec<String>) {
    let id = &pin.id;
    for (field, given) in [
        ("tree", pin.tree.is_some()),
        ("stage", pin.stage.is_some()),
        ("profile", pin.profile.is_some()),
        ("last_release", pin.last_release.is_some()),
    ] {
        if !given {
            broken.push(format!(
                "plugin {id}.{field} is missing, which schema 2 requires"
            ));
        }
    }
    if let Some(day) = &pin.last_release {
        if Date::parse(day).is_none() {
            broken.push(format!(
                "plugin {id}.last_release {day:?} is not a day, YYYY-MM-DD"
            ));
        }
    }
    held_to_stage(pin, part, broken);
    for service in &part.services {
        let asked = service
            .asks_for
            .as_deref()
            .is_some_and(|text| !text.trim().is_empty());
        if service.reaches.is_none() || !asked {
            broken.push(format!(
                "plugin {id} service {} says nothing of where it reaches or what it asks for, \
                 which every first-party service says",
                service.id
            ));
        }
    }
    let Some(profile) = &pin.profile else {
        return;
    };
    let Some(declared) = bundle
        .profile
        .iter()
        .find(|declared| declared.id == *profile)
    else {
        broken.push(format!(
            "plugin {id}.profile {profile} is not a declared profile"
        ));
        return;
    };
    let holding: BTreeSet<&str> = bundle
        .form
        .iter()
        .filter(|form| declared.beside || form.profiles.iter().any(|one| one == profile))
        .map(|form| form.id.as_str())
        .collect();
    let named: BTreeSet<&str> = part.forms.iter().map(String::as_str).collect();
    if holding != named {
        let which = if declared.beside {
            "every form, as it runs beside them,"
        } else {
            "the forms holding it"
        };
        broken.push(format!(
            "plugin {id}'s [plugin].forms names {named:?}, and for profile {profile} \
             {which} are {holding:?}"
        ));
    }
}

/// Every rule a part breaks against its pin's stage: an assembled part's one service, an
/// installed part's service taking the place it is pinned for, an offered plugin taking no
/// part's place, and no part the stack installs itself reaching the core from behind a fence,
/// which only an operator installing it can allow.
fn held_to_stage(pin: &Pin, part: &Part, broken: &mut Vec<String>) {
    let id = &pin.id;
    if pin.stage != Some(Stage::Offered) {
        for service in part.services.iter().filter(|one| one.fence != Fence::None) {
            if let Some(capability) = reaching(part, service) {
                broken.push(format!(
                    "plugin {id}'s service {} reaches the core for {capability} from behind its \
                     fence, which refuses this machine unless the operator approves \
                     core@{id}, and nobody is asked where the stack installs it itself: offer it \
                     instead",
                    service.id
                ));
            }
        }
    }
    match pin.stage {
        Some(Stage::Assembled) => {
            if part.services.len() != 1 || part.services.iter().any(|one| !one.speaks.is_empty()) {
                broken.push(format!(
                    "plugin {id} is assembled and so declares exactly one service, speaking no \
                     contract"
                ));
            }
            if part.services.iter().any(|one| one.id != *id) {
                broken.push(format!(
                    "plugin {id} is assembled and so its service.id is {id}, the id of the \
                     service it takes the place of"
                ));
            }
            let recorded = format!("{RECORDINGS}/{id}/");
            for fixture in part
                .fixtures
                .iter()
                .filter(|fixture| !fixture.starts_with(&recorded))
            {
                broken.push(format!(
                    "plugin {id} is assembled and so its claim.probe.fixture {fixture} lies \
                     under {recorded}"
                ));
            }
        }
        Some(Stage::Installed)
            if !part
                .services
                .iter()
                .any(|one| one.id == *id && one.replaces.as_deref() == Some(id.as_str())) =>
        {
            broken.push(format!(
                "plugin {id} is installed and so declares service {id} with replaces = \"{id}\""
            ));
        }
        Some(Stage::Offered) => {
            for service in part.services.iter().filter(|one| one.replaces.is_some()) {
                broken.push(format!(
                    "plugin {id} is offered and so its service {} declares no replaces: it \
                     takes the place of no part",
                    service.id
                ));
            }
        }
        Some(Stage::Installed) | None => {}
    }
}

/// Every rule the stack's own tables break against the pinned parts.
fn tables(bundle: &Bundle, parts: &BTreeMap<&str, Part>, broken: &mut Vec<String>) {
    let mut seen = BTreeSet::new();
    for profile in &bundle.profile {
        if !is_id(&profile.id) || !seen.insert(profile.id.as_str()) {
            broken.push(format!(
                "profile {:?} is not an id or is declared twice",
                profile.id
            ));
        }
    }
    let profiles = seen;
    let mut seen = BTreeSet::new();
    for form in &bundle.form {
        if !is_id(&form.id) || !seen.insert(form.id.as_str()) {
            broken.push(format!(
                "form {:?} is not an id or is declared twice",
                form.id
            ));
        }
        for profile in form
            .profiles
            .iter()
            .filter(|one| !profiles.contains(one.as_str()))
        {
            broken.push(format!(
                "form {} names profile {profile}, which is not declared",
                form.id
            ));
        }
    }
    let services: BTreeMap<&str, &Declared> = parts
        .values()
        .flat_map(|part| part.services.iter())
        .map(|one| (one.id.as_str(), one))
        .collect();
    for removed in &bundle.removed {
        if parts.contains_key(removed.id.as_str()) {
            broken.push(format!("removed {} is a pinned plugin", removed.id));
        }
        if let Some(by) = &removed.replaced_by {
            if !parts.contains_key(by.as_str()) {
                broken.push(format!(
                    "removed {} is replaced by {by}, which is not a pinned plugin",
                    removed.id
                ));
            }
        }
    }
    for wiring in &bundle.wiring {
        wired(wiring, parts, &services, broken);
    }
}

/// Every rule one bundle wiring breaks: it is a choice of filler or a link by name, and
/// names only the pinned parts' services.
fn wired(
    wiring: &lemonfiber_manifest::Wiring,
    parts: &BTreeMap<&str, Part>,
    services: &BTreeMap<&str, &Declared>,
    broken: &mut Vec<String>,
) {
    let at = format!("wiring by {}", wiring.by);
    if !services.contains_key(wiring.by.as_str()) {
        broken.push(format!(
            "{at} names {}, which no pinned plugin declares",
            wiring.by
        ));
    }
    if wiring
        .why
        .as_deref()
        .is_none_or(|why| why.trim().is_empty())
    {
        broken.push(format!("{at} gives no why"));
    }
    if wiring.each {
        broken.push(format!(
            "{at} declares each, which only a plugin's own [[ask]] may"
        ));
    }
    match (&wiring.asks, &wiring.filled_by, &wiring.to) {
        (Some(capability), Some(filler), None) => {
            let asked = parts.values().any(|part| {
                part.asks.iter().any(|ask| {
                    ask.capability == *capability
                        && !ask.each
                        && asker(part, ask).is_some_and(|by| by == wiring.by)
                })
            });
            if !asked {
                broken.push(format!(
                    "{at} chooses for {capability}, which {} does not ask once in its [[ask]]",
                    wiring.by
                ));
            }
            let fills = services.get(filler.as_str()).is_some_and(|one| {
                one.provides.iter().any(|named| named == capability)
                    || one
                        .speaks
                        .iter()
                        .any(|spoken| spoken.split('@').next() == Some(capability.as_str()))
            });
            if !fills {
                broken.push(format!(
                    "{at} chooses {filler} for {capability}, which no pinned service of that id \
                     provides or speaks"
                ));
            }
        }
        (None, None, Some(to)) => {
            if !services.contains_key(to.as_str()) {
                broken.push(format!("{at} names {to}, which no pinned plugin declares"));
            }
        }
        _ => broken.push(format!(
            "{at} is neither a choice of filler (asks, filled_by, why) nor a link by name (to, why)"
        )),
    }
}

/// The service that makes `ask`: the one it names, or the part's one service.
fn asker<'a>(part: &'a Part, ask: &'a Asked) -> Option<&'a str> {
    match &ask.service {
        Some(named) => Some(named.as_str()),
        None if part.services.len() == 1 => part.services.first().map(|one| one.id.as_str()),
        None => None,
    }
}

/// What the bundle reads of a manifest's text; nothing where it is not TOML, which the
/// pin's digest and id have already refused.
pub(crate) fn declared(manifest: &str) -> Part {
    let Ok(table) = toml::from_str::<toml::Table>(manifest) else {
        return Part::default();
    };
    let text = |value: &Value, key: &str| value.get(key).and_then(Value::as_str).map(str::to_owned);
    let words = |value: Option<&Value>| -> Vec<String> {
        value
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default()
    };
    let entries = |key: &str| -> Vec<Value> {
        table
            .get(key)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let services = entries("service")
        .iter()
        .map(|one| Declared {
            id: text(one, "id").unwrap_or_default(),
            fence: fence(one),
            fronts: text(one, "fronts"),
            renders: text(one, "shape").as_deref() == Some(Shape::Render.name()),
            egress: one.get("egress").is_some(),
            provides: words(one.get("provides")),
            speaks: words(one.get("speaks")),
            replaces: text(one, "replaces"),
            reaches: text(one, "reaches"),
            asks_for: text(one, "asks_for"),
        })
        .collect();
    let asks = entries("ask")
        .iter()
        .map(|one| Asked {
            capability: text(one, "capability").unwrap_or_default(),
            service: text(one, "service"),
            each: one.get("each").and_then(Value::as_bool).unwrap_or(false),
        })
        .collect();
    let mut fixtures = Vec::new();
    fixtured(&Value::Table(table.clone()), &mut fixtures);
    Part {
        services,
        asks,
        forms: words(table.get("plugin").and_then(|plugin| plugin.get("forms"))),
        fixtures,
        tables: STACK_TABLES
            .into_iter()
            .filter(|name| table.contains_key(*name))
            .collect(),
    }
}

/// What of a fence `service` runs behind, which refuses it this machine: the one it declares,
/// or the one it is given where it is held inside the stack, or is confined and publishes a
/// port on a network of its own.
fn fence(service: &Value) -> Fence {
    let network = service.get("network");
    let declares = |key: &str| {
        network
            .and_then(|network| network.get(key))
            .is_some_and(|value| value.as_bool() != Some(false))
    };
    let confined = service.get("posture").and_then(Value::as_str) == Some("confined");
    let publishes = ["port", "publish", "speaks", "metrics"]
        .iter()
        .any(|key| service.get(*key).is_some());
    if declares("fenced") {
        Fence::Declared
    } else if declares("internal")
        || (confined && publishes && !declares("via") && !declares("fronted"))
    {
        Fence::Given
    } else {
        Fence::None
    }
}

/// The capability `service` of `part` reaches the core for, where it does.
fn reaching(part: &Part, service: &Declared) -> Option<&'static str> {
    let speaks = |one: &Declared, capability: &str, major: u32| {
        one.speaks.iter().any(|spoken| {
            spoken.split_once('@').is_some_and(|(named, version)| {
                named == capability && version.split('.').next() == Some(major.to_string().as_str())
            })
        })
    };
    REACHING_THE_CORE
        .into_iter()
        .find(|(capability, major)| {
            speaks(service, capability, *major)
                || (*capability == RENDERING
                    && part.services.iter().any(|one| {
                        one.fronts.as_deref() == Some(service.id.as_str())
                            && speaks(one, capability, *major)
                    }))
        })
        .map(|(capability, _)| capability)
}

/// Every `fixture` value anywhere in `value`.
fn fixtured(value: &Value, found: &mut Vec<String>) {
    match value {
        Value::Table(table) => {
            for (key, inner) in table {
                match (key.as_str(), inner) {
                    ("fixture", Value::String(path)) => found.push(path.clone()),
                    _ => fixtured(inner, found),
                }
            }
        }
        Value::Array(list) => list.iter().for_each(|inner| fixtured(inner, found)),
        _ => {}
    }
}
