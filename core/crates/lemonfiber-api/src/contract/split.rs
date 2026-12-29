//! The contract as the directory it is committed as.
//!
//! One file per kind, one file per definition, and the lists that are not kinds in
//! files of their own, all named by an index. Every definition sits in `defs/`
//! whether one kind carries it or nine: a definition shared by several kinds is then
//! written once, a kind's file is its envelope and nothing else, and every reference
//! in the directory has one form, a path to a file.

use std::collections::BTreeMap;

use lemonfiber_ports::service::SINCE;
use schemars::Schema;
use serde::Serialize;
use serde_json::Value;

use super::example::{of_action, of_kind, Kept};
use super::layout::{rendered, Files};
use super::path::INDEX;
use super::Contract;
use crate::events::wire::{Audience, Nature};
use crate::routing::Route;

/// Where the kinds are, inside the contract's directory.
const KINDS: &str = "kinds";

/// Where the definitions are, inside the contract's directory.
const DEFS: &str = "defs";

/// The actions a key may call, inside the contract's directory.
const KEY_CALLABLE: &str = "key-callable.json";

/// Where each request body is described, a file per route, inside the contract's
/// directory.
const BODIES: &str = "bodies";

/// Where each action the surface takes is listed, a file per action, inside the
/// contract's directory.
const ACTIONS: &str = "actions";

/// The reads the surface serves, inside the contract's directory.
const READS: &str = "reads.json";

/// Where the routes the surface serves are listed, a file per path, inside the
/// contract's directory.
const ROUTES: &str = "routes";

/// What a member's surface may not show, inside the contract's directory.
const HOUSEHOLD_WORDS: &str = "household-words.json";

/// Where the refusals a request may meet are, a file per code family, inside the
/// contract's directory.
const REFUSALS: &str = "refusals";

/// The one reference form `schemars` writes: a definition carried beside the schema.
const LOCAL: &str = "#/$defs/";

/// One kind of event, as the index lists it.
#[derive(Debug, Serialize)]
struct Event {
    /// The file holding the schema of the envelope it is said in.
    schema: String,
    /// Whether a newer event of this kind replaces an older one.
    nature: Nature,
    /// Who on the shared stream hears it.
    audience: Audience,
}

/// The event stream, as the index describes it.
#[derive(Debug, Serialize)]
struct Events {
    /// The longest the stream says nothing before it says it is still there, in seconds.
    heartbeat_seconds: u64,
    /// Each kind of event, to what it is.
    kinds: BTreeMap<String, Event>,
}

/// What the index says: the wire version, and where everything else is.
#[derive(Debug, Serialize)]
struct Index {
    /// The wire version every file in the directory belongs to.
    api_version: u32,
    /// Each action the surface takes, to the file listing it.
    actions: BTreeMap<String, String>,
    /// Each route that takes a body, to the file describing that body.
    bodies: BTreeMap<String, String>,
    /// The event stream.
    events: Events,
    /// The file listing every action a key may call.
    key_callable: &'static str,
    /// `kind` to the file holding the schema of the envelope carrying it.
    kinds: BTreeMap<String, String>,
    /// The file listing every read the surface serves.
    reads: &'static str,
    /// Each path the surface serves a route at, to the file listing its routes.
    routes: BTreeMap<String, String>,
    /// Each code family, to the file listing the codes of it a refusal may carry.
    refusals: BTreeMap<String, String>,
    /// Each kind and each action, to the file holding its example.
    examples: Kept,
    /// The file of what a member's surface may not show, where the contract carries it.
    #[serde(skip_serializing_if = "Option::is_none")]
    household_words: Option<&'static str>,
}

impl Contract {
    /// Every file of the contract's directory, keyed by its path inside it.
    ///
    /// # Errors
    ///
    /// Every fault that would make the directory describe something other than the
    /// types: a definition two kinds describe differently, which one file cannot hold,
    /// a reference in a form this does not rewrite, which would point at nothing once
    /// the definitions are no longer beside it, and kinds written in two dialects.
    pub fn files(&self) -> Result<Files, Vec<String>> {
        let mut files = Files::new();
        let mut faults = Vec::new();
        let mut defs: BTreeMap<String, Value> = BTreeMap::new();
        let mut kinds = BTreeMap::new();
        let mut written_in: Option<Value> = None;

        let mut held = Held {
            defs: &mut defs,
            written_in: &mut written_in,
            faults: &mut faults,
        };
        for (kind, schema) in &self.kinds {
            let path = format!("{KINDS}/{kind}.json");
            held.file(&mut files, &path, kind, schema);
            kinds.insert(kind.clone(), path);
        }
        let mut bodies = BTreeMap::new();
        for (route, schema) in &self.bodies {
            let path = format!("{BODIES}/{}.json", slug(route));
            held.file(&mut files, &path, route, schema);
            bodies.insert(route.clone(), path);
        }

        let mut actions = BTreeMap::new();
        for action in &self.actions {
            let path = format!("{ACTIONS}/{}.json", action.action);
            let mut listed = serde_json::to_value(action).unwrap_or_default();
            for argument in listed
                .get_mut("arguments")
                .and_then(Value::as_array_mut)
                .into_iter()
                .flatten()
            {
                let carried = argument
                    .get_mut("type")
                    .and_then(Value::as_object_mut)
                    .and_then(|shape| shape.remove("$defs"));
                if let Some(Value::Object(carried)) = carried {
                    held.carried(carried, &path);
                }
            }
            pointed(&mut listed, "../defs/", &path, held.faults);
            unmarked(&mut listed);
            put(&mut files, &path, &listed);
            actions.insert(action.action.to_owned(), path);
        }

        for (name, mut shape) in defs {
            let path = format!("{DEFS}/{name}.json");
            pointed(&mut shape, "", &path, &mut faults);
            unmarked(&mut shape);
            // A definition is an object or a boolean, as `schemars` writes every one, so
            // it is always a schema; the empty one on the impossible branch keeps this
            // free of a line no test can reach.
            let schema = Schema::try_from(shape).unwrap_or_default();
            put(&mut files, &path, &dialect(schema, written_in.as_ref()));
        }

        put(&mut files, KEY_CALLABLE, &self.key_callable);
        put(&mut files, READS, &self.reads);
        let routes = self.routes_listed(&mut files, &mut faults);
        let mut refusals = BTreeMap::new();
        for (family, listed) in by_family(&self.refusals) {
            let path = format!("{REFUSALS}/{family}.json");
            put(&mut files, &path, &listed);
            refusals.insert(family.to_owned(), path);
        }
        let mut examples = Kept::default();
        for (kind, envelope) in &self.examples.kinds {
            let path = of_kind(kind);
            put(&mut files, &path, envelope);
            examples.kinds.insert(kind.clone(), path);
        }
        for (action, acted) in &self.examples.actions {
            let path = of_action(action);
            put(&mut files, &path, acted);
            examples.actions.insert(action.clone(), path);
        }
        if let Some(words) = &self.household_words {
            put(&mut files, HOUSEHOLD_WORDS, words);
        }
        let index = Index {
            api_version: self.api_version,
            actions,
            bodies,
            events: self.events_listed(&kinds, &mut faults),
            key_callable: KEY_CALLABLE,
            kinds,
            reads: READS,
            routes,
            refusals,
            examples,
            household_words: self.household_words.as_ref().map(|_| HOUSEHOLD_WORDS),
        };
        put(&mut files, INDEX, &index);

        if faults.is_empty() {
            Ok(files)
        } else {
            Err(faults)
        }
    }
}

impl Contract {
    /// Each path the surface serves a route at, to the file its routes are written in,
    /// a file per path; two paths named alike, which one file cannot hold apart, are a
    /// fault.
    fn routes_listed(
        &self,
        files: &mut Files,
        faults: &mut Vec<String>,
    ) -> BTreeMap<String, String> {
        let mut at: BTreeMap<&str, Vec<&Route>> = BTreeMap::new();
        for route in &self.routes {
            at.entry(route.path).or_default().push(route);
        }
        let mut routes = BTreeMap::new();
        let mut named: BTreeMap<String, &str> = BTreeMap::new();
        for (route, served) in at {
            let path = format!("{ROUTES}/{}.json", slug(route));
            if let Some(first) = named.insert(path.clone(), route) {
                faults.push(format!(
                    "{first} and {route} would both be listed in {path}"
                ));
            }
            put(files, &path, &served);
            routes.insert(route.to_owned(), path);
        }
        routes
    }

    /// The event stream as the index lists it, each kind pointed at the file its kind is
    /// described in; a kind of event no kind describes, or describes otherwise, is a fault.
    fn events_listed(&self, kinds: &BTreeMap<String, String>, faults: &mut Vec<String>) -> Events {
        let mut listed = BTreeMap::new();
        for (kind, said) in &self.events.kinds {
            match (self.kinds.get(kind), kinds.get(kind)) {
                (Some(described), Some(path)) if *described == said.schema => {
                    listed.insert(
                        kind.clone(),
                        Event {
                            schema: path.clone(),
                            nature: said.nature,
                            audience: said.audience,
                        },
                    );
                }
                _ => faults.push(format!(
                    "the stream says {kind}, and no kind describes the envelope it is said in"
                )),
            }
        }
        Events {
            heartbeat_seconds: self.events.heartbeat_seconds,
            kinds: listed,
        }
    }
}

/// `refusals` by the code family each belongs to, the part of its code before the dash.
fn by_family<T>(refusals: &BTreeMap<String, T>) -> BTreeMap<&str, BTreeMap<&str, &T>> {
    let mut families: BTreeMap<&str, BTreeMap<&str, &T>> = BTreeMap::new();
    for (code, listed) in refusals {
        let family = code
            .split_once('-')
            .map_or(code.as_str(), |(family, _)| family);
        families.entry(family).or_default().insert(code, listed);
    }
    families
}

/// A route as the name of the files its body and its methods are described in: the
/// path past `/api/`, its segments joined by a dash.
fn slug(route: &str) -> String {
    route
        .trim_start_matches("/api/")
        .replace('/', "-")
        .replace(['{', '}'], "")
}

/// What every schema written into the directory shares while it is written: the
/// definitions pulled out of them, the dialect they are written in, and every fault
/// found so far.
struct Held<'a> {
    defs: &'a mut BTreeMap<String, Value>,
    written_in: &'a mut Option<Value>,
    faults: &'a mut Vec<String>,
}

impl Held<'_> {
    /// Write one schema at `path`, its definitions moved into the shared directory and
    /// every reference to them pointed there; `named` is what a fault calls it.
    fn file(&mut self, files: &mut Files, path: &str, named: &str, schema: &Schema) {
        let mut envelope = schema.clone();
        match (&*self.written_in, envelope.get("$schema")) {
            (None, Some(dialect)) => *self.written_in = Some(dialect.clone()),
            (Some(held), Some(dialect)) if held != dialect => self.faults.push(format!(
                "{path} is written in {dialect} and a schema before it in {held}, so the \
                 definitions they share have no one dialect to name"
            )),
            _ => {}
        }
        if let Some(Value::Object(carried)) = envelope.remove("$defs") {
            self.carried(carried, named);
        }
        for value in envelope
            .as_object_mut()
            .into_iter()
            .flat_map(|object| object.values_mut())
        {
            pointed(value, "../defs/", path, self.faults);
            unmarked(value);
        }
        put(files, path, &envelope);
    }

    /// Hold each definition of `carried` in the shared directory; `named` is what a fault
    /// calls what carried them.
    fn carried(&mut self, carried: serde_json::Map<String, Value>, named: &str) {
        for (name, shape) in carried {
            match self.defs.get(&name) {
                Some(held) if *held != shape => self.faults.push(format!(
                    "{name} is described one way by {named} and another way by a schema \
                     before it, and one file can hold only one of them"
                )),
                Some(_) => {}
                None => {
                    self.defs.insert(name, shape);
                }
            }
        }
    }
}

/// One file into the set.
fn put<T: Serialize + ?Sized>(files: &mut Files, path: &str, value: &T) {
    files.insert(path.to_owned(), rendered(value));
}

/// A definition as a document of its own, naming the dialect the kinds are written in.
///
/// A reader handed one file has nothing else to learn the dialect from, and the two
/// dialects the generators reading this are split across read a `$ref` differently.
fn dialect(mut schema: Schema, written_in: Option<&Value>) -> Schema {
    if let Some(dialect) = written_in {
        schema.insert("$schema".to_owned(), dialect.clone());
    }
    schema
}

/// `node` without the minor a capability contract's field was added at, which the surface,
/// versioned whole by its wire version, does not carry.
fn unmarked(node: &mut Value) {
    match node {
        Value::Object(fields) => {
            fields.remove(SINCE);
            fields.values_mut().for_each(unmarked);
        }
        Value::Array(items) => items.iter_mut().for_each(unmarked),
        _ => {}
    }
}

/// Every reference under `node` rewritten from the definition beside it to the
/// definition's own file, reached from `to_defs`.
fn pointed(node: &mut Value, to_defs: &str, path: &str, faults: &mut Vec<String>) {
    match node {
        Value::Object(fields) => {
            if let Some(Value::String(reference)) = fields.get_mut("$ref") {
                match reference.strip_prefix(LOCAL) {
                    Some(name) if !name.is_empty() && !name.contains('/') => {
                        *reference = format!("{to_defs}{name}.json");
                    }
                    _ => faults.push(format!(
                        "{path} refers to {reference}, which is not a definition this \
                         directory holds a file for"
                    )),
                }
            }
            for value in fields.values_mut() {
                if !value.is_string() {
                    pointed(value, to_defs, path, faults);
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                pointed(item, to_defs, path, faults);
            }
        }
        _ => {}
    }
}
