//! Where the stack's services reach the core to tell it what happened, and the
//! certificate they pin there.

use url::Url;

use crate::app::Ctx;

/// The name a container reaches this machine by.
pub const HOST: &str = "host.docker.internal";

/// Where a service tells the core what happened, on the listener containers reach.
pub const PATH: &str = "/api/notify/events";

/// Where a service tells the core what happened, and the certificate it pins there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Told {
    /// The whole address an event is posted to.
    pub address: String,
    /// SHA-256 over the DER encoding of the certificate presented there, lower-case hex.
    pub pin: String,
}

/// Where the stack's services reach the core: the address the operator wrote down, which the
/// web surface answers, or `host.docker.internal` at the port a run has served the listener
/// on, with no path, and the certificate they pin there, the same at both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Served {
    /// The scheme, host and port.
    pub base: String,
    /// SHA-256 over the DER encoding of the certificate presented there, lower-case hex.
    pub pin: String,
}

/// Where the stack's services tell the core what happened: [`served`] at [`PATH`].
///
/// # Errors
///
/// Why no service can be told one.
pub(crate) fn address(ctx: &Ctx) -> Result<Told, String> {
    served(ctx).map(|served| Told {
        address: format!("{}{PATH}", served.base),
        pin: served.pin,
    })
}

/// Where the stack's services reach the core, and the certificate they pin there.
///
/// # Errors
///
/// Why no service can reach it.
pub(crate) fn served(ctx: &Ctx) -> Result<Served, String> {
    if let Some(written) = ctx.settings.events_address.as_deref() {
        return Ok(Served {
            base: written_base(written)?,
            pin: crate::listener::pinned(ctx)?,
        });
    }
    let (port, pin) = crate::listener::reached(ctx)?;
    Ok(Served {
        base: format!("https://{HOST}:{port}"),
        pin,
    })
}

/// The address the operator wrote, without a trailing slash, where it is an `https`
/// address with a host and nothing a service could be misled by.
fn written_base(written: &str) -> Result<String, String> {
    Url::parse(written)
        .ok()
        .filter(|url| {
            url.scheme() == "https"
                && url.has_host()
                && url.username().is_empty()
                && url.password().is_none()
                && url.query().is_none()
                && url.fragment().is_none()
                && matches!(url.path(), "" | "/")
        })
        .map(|_| written.trim_end_matches('/').to_owned())
        .ok_or_else(|| {
            format!(
                "{} is {written}, which is not an https address of the web interface with \
                 nothing after its host and port",
                crate::config::EVENTS_ADDRESS_KEY
            )
        })
}

#[cfg(test)]
mod tests;
