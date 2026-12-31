//! A machine connected to a media server the operator runs themselves.

use crate::app::Ctx;

/// Record, on the machine of `ctx`, that a server of the operator's own, which runs on that
/// machine, is connected in the place of `service`.
pub(crate) fn connected_as(ctx: &Ctx, service: &str) {
    let record = format!(
        r#"{{"service":"{service}","mark":"a1b2c3",
            "server":{{"id":"4815162342","name":"Living room","version":"10.11.11"}},
            "address":"http://192.168.1.20:8096",
            "account":{{"name":"lemonfiber-a1b2c3","id":"ours"}},"reach":"open",
            "line":{{"address":"http://192.168.1.20:8096","this_machine":["192.168.1.20"],
                "port":8096,"tls_port":8920}}}}"#
    );
    let at = crate::app::targets::beside_env(ctx, crate::config::paths::CONNECTED);
    let made = at.as_ref().and_then(|at| at.parent());
    assert!(made.is_some_and(|made| std::fs::create_dir_all(made).is_ok()));
    assert!(at.is_some_and(|at| std::fs::write(at, record).is_ok()));
}
