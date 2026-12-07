use super::{bundle, catalogue, files, refused, PART, TABLES};
use crate::read;

/// The egress's image as the bundle pins it, before the pins.
fn egress(image: &str, tag: &str, digest: &str) -> String {
    format!("[egress]\nimage = \"{image}\"\ntag = \"{tag}\"\ndigest = \"{digest}\"\n\n")
}

/// A part with a service declaring `egress` is read only where the bundle pins the egress's
/// image, and that pin is held to where the egress is published, a release or a commit
/// image, and a digest, as the fence's is.
#[test]
fn a_part_declaring_egress_needs_the_egress_image_pinned_and_held_to_its_shape() {
    let carried = PART.replace(
        "asks_for = \"The articles each download is made of\"",
        "asks_for = \"The articles each download is made of\"\n\n[service.egress]\nhosts = [{ host = \"api.themoviedb.org\", read_from = [\"server/api/themoviedb/index.ts:186\"] }]",
    );
    let files = files();
    let digest = format!("sha256:{}", "a".repeat(64));
    let with = |pinned: &str| format!("{TABLES}\n{pinned}");
    let catalogued = |name: &str, tables: &str| {
        catalogue(
            name,
            &bundle(&carried, &files, &[], tables),
            "sabnzbd",
            &carried,
            &files,
        )
    };

    let unpinned = refused(&catalogued("egress-unpinned", TABLES));
    assert!(
        unpinned.iter().any(|line| line
            .contains("plugin sabnzbd's service sabnzbd declares egress")
            && line.contains("[egress]")),
        "{unpinned:?}"
    );
    let pinned = read(&catalogued(
        "egress-pinned",
        &with(&egress("ghcr.io/lemonfiber/egress", "0.20.0", &digest)),
    ));
    assert_eq!(
        pinned
            .ok()
            .and_then(|(bundle, _)| bundle.egress)
            .map(|image| image.reference()),
        Some(format!("ghcr.io/lemonfiber/egress:0.20.0@{digest}"))
    );
    let commit = read(&catalogued(
        "egress-commit",
        &with(&egress(
            "ghcr.io/lemonfiber/egress",
            "main-0a6388206544",
            &digest,
        )),
    ));
    assert!(commit.is_ok(), "{commit:?}");

    for (name, pinned, said) in [
        (
            "egress-elsewhere",
            egress("ghcr.io/else/egress", "0.20.0", &digest),
            "egress.image is ghcr.io/else/egress, and the egress is published as ghcr.io/lemonfiber/egress",
        ),
        (
            "egress-fence-image",
            egress("ghcr.io/lemonfiber/fence", "0.20.0", &digest),
            "egress.image is ghcr.io/lemonfiber/fence",
        ),
        (
            "egress-tag",
            egress("ghcr.io/lemonfiber/egress", "v0.20.0", &digest),
            "egress.tag v0.20.0 is not a release",
        ),
        (
            "egress-short-commit",
            egress("ghcr.io/lemonfiber/egress", "main-0a638820654", &digest),
            "egress.tag main-0a638820654 is not a release",
        ),
        (
            "egress-digest",
            egress("ghcr.io/lemonfiber/egress", "0.20.0", "sha256:abc"),
            "egress.digest is not written",
        ),
    ] {
        let broken = refused(&catalogued(name, &with(&pinned)));
        assert!(
            broken.iter().any(|line| line.contains(said)),
            "{name}: {broken:?}"
        );
    }
}

/// A part declaring no egress needs no egress image pinned.
#[test]
fn a_part_declaring_no_egress_needs_no_egress_image() {
    let files = files();
    let read = read(&catalogue(
        "egress-none",
        &bundle(PART, &files, &[], TABLES),
        "sabnzbd",
        PART,
        &files,
    ));

    assert!(
        read.as_ref()
            .is_ok_and(|(bundle, _)| bundle.egress.is_none()),
        "{read:?}"
    );
}
