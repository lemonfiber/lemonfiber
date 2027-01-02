//! `quality.sync`: what a quality sync is asked, the service that holds each curator's
//! quality profiles to the preset the operator chose.

use lemonfiber_ports::media::Kind;
use lemonfiber_ports::media::preset::Preset;
use lemonfiber_ports::service::{Applied, Catalogued, Edited, Profiled, Reapplied, Syncing};

use super::{CURATOR, CURATOR_PORT};
use crate::conformance::Placeholder;

crate::contract! {
    /// `quality.sync`: a quality sync.
    pub mod sync = "quality.sync" @ 1 holds [
        crate::Held::kept("hand-edits", "A configuration edited by hand"),
    ] {
        impl Syncing {
            /// Hold one curator's profiles to a preset.
            fn apply(refer profiled: &Profiled as Profiled) -> Applied where asks = Asked {
                profiled: profiled(),
            };
            /// The preset it last applied to the curator of one kind of video.
            fn applied(value which: Kind) -> Option<Preset> where asks = Asked { which: Kind::Tv };
            /// The hand-edited configuration putting one curator's profiles back would
            /// replace and what it would write, both whole, with nothing written.
            fn edited(refer profiled: &Profiled as Profiled) -> Option<Edited> where secret = &["/on_disk", "/preset"], asks = Asked {
                profiled: profiled(),
            };
            /// Put one curator's profiles back over a hand edit, and the configuration it
            /// replaced and what it wrote.
            fn reapply(refer profiled: &Profiled as Profiled) -> Reapplied where secret = &["/replaced/on_disk", "/replaced/preset"], asks = Asked {
                profiled: profiled(),
            };
            /// What the catalogue gives one curator's preset, with nothing written.
            fn intended(refer profiled: &Profiled as Profiled) -> Catalogued where since = 1, asks = Asked {
                profiled: profiled(),
            };
        }
    }
}

/// The curator of television, held to the balanced preset, as every case asks it.
fn profiled() -> Profiled {
    Profiled {
        which: Kind::Tv,
        host: CURATOR.to_owned(),
        port: CURATOR_PORT,
        api_key: Placeholder::Minted.written(),
        preset: Preset::Balanced,
    }
}
