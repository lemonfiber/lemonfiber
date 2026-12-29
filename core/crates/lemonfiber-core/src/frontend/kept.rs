/// Whether a name within the app is one its tree keeps for itself, such as `.git` or
/// `.gitattributes`, rather than one of the app's files: every name led by a dot.
///
/// Its own file so the binary's build script can `include!` it and leave out of the
/// embedded app exactly what this crate refuses to serve, rather than naming it again.
#[must_use]
pub fn kept_by_the_tree(name: &std::ffi::OsStr) -> bool {
    name.as_encoded_bytes().starts_with(b".")
}
