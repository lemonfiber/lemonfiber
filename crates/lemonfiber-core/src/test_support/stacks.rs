//! The stacks a test reads: the one this build carries, and a small one.

/// The stack this build carries inside it, as a machine that
/// has chosen no stack directory yet holds it.
pub(crate) fn embedded() -> crate::stack::Source {
    crate::stack::Source::Embedded(&crate::stack::BUNDLED)
}

/// The stack this build carries inside it, with no service of it declaring an exporter.
pub(crate) fn unmetered() -> crate::stack::Source {
    static UNMETERED: std::sync::LazyLock<crate::stack::Carried> =
        std::sync::LazyLock::new(|| crate::stack::Carried {
            manifest: Box::leak(lemonfiber_fixtures::stack::unmetered().into_boxed_str()),
            files: crate::stack::BUNDLED.files,
        });
    crate::stack::Source::Embedded(&UNMETERED)
}

/// The stack this build carries inside it, without its door.
pub(crate) fn doorless() -> crate::stack::Source {
    static DOORLESS: std::sync::LazyLock<crate::stack::Carried> =
        std::sync::LazyLock::new(|| crate::stack::Carried {
            manifest: Box::leak(
                lemonfiber_fixtures::stack::assembled_without(&["door"]).into_boxed_str(),
            ),
            files: crate::stack::BUNDLED.files,
        });
    crate::stack::Source::Embedded(&DOORLESS)
}

/// A small stack with a service of each kind a test needs: its manifest and the files it
/// writes beside it.
pub(crate) static STACKLET: crate::stack::Carried = crate::stack::Carried {
    manifest: include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/stacklet.toml"
    )),
    files: &STACKLET_FILES,
};

/// What [`STACKLET`] writes beside its manifest.
static STACKLET_FILES: include_dir::Dir<'_> =
    include_dir::include_dir!("$CARGO_MANIFEST_DIR/tests/fixtures/stacklet");
