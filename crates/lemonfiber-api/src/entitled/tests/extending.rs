//! Who may install or update a plugin, and so be answered with what it settled.

use lemonfiber_core::app::plugins::{Asked, Consent};
use lemonfiber_core::app::Command;
use lemonfiber_core::keys::Scope;
use lemonfiber_core::plugin::Source;

use super::super::{may, Door, Permitted};
use super::{key, member, ASKING};
use crate::admission::Caller;

/// An install and an update of a plugin, as their actions ask them.
fn acts() -> [Command; 2] {
    [
        Command::Plugins(Asked::Install {
            source: Source::named("komga"),
            signers: Vec::new(),
            consent: Consent::default(),
        }),
        Command::Plugins(Asked::Update {
            plugin: "komga".to_owned(),
            source: Source::named("komga"),
            signers: Vec::new(),
            consent: Consent::default(),
        }),
    ]
}

/// Installing and updating a plugin are the operator's, from a session or the machine:
/// refused to a member, to a key of either scope by its scope, and to a member's key, so
/// no credential but the operator's is answered with the record either settles.
#[test]
fn installing_or_updating_a_plugin_is_the_operators_alone() {
    for act in acts() {
        for operator in [Caller::Operator, Caller::Machine] {
            assert_eq!(
                may(&operator, Door::Acting, act.clone()),
                Permitted::This(act.clone())
            );
        }
        assert_eq!(
            may(&member(), Door::Acting, act.clone()),
            Permitted::Nothing
        );
        for scope in [Scope::Act, Scope::Read] {
            assert_eq!(
                may(&key(scope.clone()), Door::Acting, act.clone()),
                Permitted::NotForAKey(scope.written())
            );
        }
        let theirs = key(Scope::Member {
            id: ASKING.to_owned(),
            name: "ana".to_owned(),
        });
        assert_eq!(may(&theirs, Door::Acting, act), Permitted::Nothing);
    }
}
