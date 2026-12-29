//! What a surface asks of the core for itself, which no caller may ask.

use lemonfiber_core::app::{Command, Exporting, Selecting, Surfacing};

use super::super::{may, Door, Permitted};
use super::{key, member};
use crate::admission::Caller;

/// What a surface asks of the core for itself is never a caller's to ask: a member or a
/// key naming the operator's gather, an export of the services' log lines, or any other
/// of them, is given nothing.
#[test]
fn a_surface_command_is_nobodys_to_ask_but_the_surfaces() {
    let gather = || Command::Surface(Surfacing::Gather { now: true });
    let export = || {
        Command::Surface(Surfacing::Export(Exporting::Selected(Selecting {
            forms: Vec::new(),
            services: Vec::new(),
            tail: 1,
            least: None,
            text: None,
        })))
    };
    for asked in [gather, export] {
        for caller in [
            member(),
            key(lemonfiber_core::keys::Scope::Read),
            key(lemonfiber_core::keys::Scope::Act),
        ] {
            for door in [Door::Reading, Door::Acting] {
                assert_eq!(
                    may(&caller, door, asked()),
                    Permitted::Nothing,
                    "{caller:?}"
                );
            }
        }
        assert_eq!(
            may(&Caller::Operator, Door::Acting, asked()),
            Permitted::This(asked())
        );
    }
}
