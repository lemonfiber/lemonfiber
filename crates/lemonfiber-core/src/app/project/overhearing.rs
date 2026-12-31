//! What answers name lookups at this machine's own addresses, which a container in a VPN guard's
//! network can ask directly while the guard starts: a packet to this machine needs no second hop.
//!
//! Asked by one run of the fence image on the host's network, holding no capability, for the
//! one name every resolver answers itself.

use std::net::IpAddr;
use std::time::Duration;

use super::super::Ctx;
use super::fencing::engine;
use crate::app::engine::registry::one_off;
use crate::fence::asking::{unanswered, MEMORY};
use crate::ports::program::{Ended, Joined, Run};
use crate::project::entry::{DROPPED, PROCESSES, SECURITY};

/// What runs the script, in the fence image.
const SHELL: &str = "/bin/sh";

/// Prints each address it is given at which something answers a name lookup, whatever it
/// answers, all of them asked at once.
const SCRIPT: &str = "\
for at in \"$@\"; do
( said=\"$(nslookup -type=a -timeout=2 localhost \"$at\" 2>&1)\"
case \"$said\" in *Name:*|*\"an't find\"*) echo \"$at\" ;; esac ) &
done
wait";

/// The name the script is told it runs under.
const CALLED: &str = "sh";

/// How long the run is given, less than a check of the doctor is.
const WITHIN: Duration = Duration::from_secs(12);

/// The most of what it writes that is read.
const READ_AT_MOST: usize = 4096;

/// What the engine is asked.
const ASKING: &str = "whether anything answers name lookups at this machine's own addresses";

/// Each of this machine's own addresses at which something answers a name lookup.
///
/// # Errors
///
/// Why that is not known.
pub(crate) async fn resolvers(ctx: &Ctx) -> Result<Vec<IpAddr>, String> {
    let image =
        lemonfiber_bundled::FENCE.ok_or("this lemonfiber pins no fence image to ask with")?;
    let addresses: Vec<IpAddr> = super::host_addresses(ctx)
        .into_iter()
        .filter(|address| !address.is_loopback())
        .collect();
    if addresses.is_empty() {
        return Err("this machine's own addresses are not known before the first start".to_owned());
    }
    let engine = engine(ctx);
    let run = Run {
        image: image.to_owned(),
        program: Some(SHELL.to_owned()),
        args: ["-c", SCRIPT, CALLED]
            .map(str::to_owned)
            .into_iter()
            .chain(addresses.iter().map(IpAddr::to_string))
            .collect(),
        env: Vec::new(),
        handed: None,
        user: None,
        security_opt: SECURITY.map(str::to_owned).to_vec(),
        cap_drop: DROPPED.map(str::to_owned).to_vec(),
        cap_add: Vec::new(),
        sysctls: std::collections::BTreeMap::new(),
        devices: Vec::new(),
        tmpfs: std::collections::BTreeMap::new(),
        pids_limit: i64::from(PROCESSES),
        read_only: true,
        memory: Some(MEMORY),
        bound: None,
        within: WITHIN,
        read_at_most: READ_AT_MOST,
        network: Joined::Host,
        pull: engine.fetching.is_some(),
    };
    let ran = one_off(engine.program, engine.fetching, &run)
        .await
        .map_err(|why| why.to_string())?;
    match ran.ended {
        Ended::Exited(0) => {
            let said = String::from_utf8_lossy(&ran.stdout);
            let named: Vec<&str> = said.lines().map(str::trim).collect();
            Ok(addresses
                .into_iter()
                .filter(|address| named.contains(&address.to_string().as_str()))
                .collect())
        }
        ended => Err(unanswered(ended, ASKING)),
    }
}

#[cfg(test)]
mod tests;
