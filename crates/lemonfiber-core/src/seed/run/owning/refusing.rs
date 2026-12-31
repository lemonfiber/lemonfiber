//! What is said of a part somebody else holds, and how it comes to be lemonfiber's again.

use crate::plugin::Accounts;

/// Why lemonfiber leaves `name`, which somebody else holds, as it is, naming the settings
/// `held`, of the secrets it holds for it, and how it is freed: by deleting where its
/// `accounts` are kept, or by resetting its configuration where its plugin names nowhere; and by
/// a new code where it is claimed with one.
pub(crate) fn refusal(name: &str, held: &[String], accounts: Option<&Accounts>) -> String {
    if let Some(recoded) = accounts.and_then(|accounts| accounts.recoded(name)) {
        return format!(
            "{name} is claimed already by an account lemonfiber did not claim it for, and \
             lemonfiber does not take it from them. If that was not you, {recoded}."
        );
    }
    let secrets = match held {
        [] => "the secret its plugin minted".to_owned(),
        [one] => format!("the secret {one}"),
        many => format!("the secrets {}", many.join(", ")),
    };
    let freed = accounts.map_or_else(
        || {
            format!(
                "If that was not you, someone else on your network claimed it first: reset \
                 {name}'s configuration and run lemonfiber seed to claim it."
            )
        },
        |accounts| {
            let plugin = &accounts.plugin;
            let keeping = match accounts.trees.as_slice() {
                [_] => "keeps",
                _ => "keep",
            };
            format!(
                "Only a {name} holding no account can be claimed. If that was not you, remove \
                 {plugin}, delete {}, which {keeping} its accounts, and install {plugin} again.",
                accounts.listed()
            )
        },
    );
    let changed = match held {
        [one] => format!(
            "If you changed its password there, set it back to the one lemonfiber holds, which you \
             see with lemonfiber credentials --reveal {}, then run lemonfiber seed. ",
            crate::shell::typed(one, crate::platform::HOST_OS)
        ),
        _ => String::new(),
    };
    format!(
        "{name} is held by somebody whose credential is not {secrets}, which lemonfiber holds \
         for it, so lemonfiber does not sign in to it, and lemonfiber does not take it from \
         them. {changed}{freed}"
    )
}
