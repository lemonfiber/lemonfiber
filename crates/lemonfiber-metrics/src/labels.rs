//! A series' identity: its name and labels, the name held under [`NAME`] as Prometheus
//! holds it.

use std::collections::BTreeMap;

/// The label a series' name is held under.
pub const NAME: &str = "__name__";

/// A series' labels, its name among them under [`NAME`].
pub type Labels = BTreeMap<String, String>;

/// The name `labels` hold, where they hold one.
#[must_use]
pub fn name(labels: &Labels) -> Option<&str> {
    labels.get(NAME).map(String::as_str)
}

/// Whether `name` is a label name: a letter or `_` first, then letters, digits and `_`.
#[must_use]
pub fn is_label_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && chars.all(|rest| rest.is_ascii_alphanumeric() || rest == '_')
}
