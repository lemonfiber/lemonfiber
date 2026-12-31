//! A proof that runs the image's own program: the container it runs in, settled from the
//! record of the service it proves, and what the run came to.

mod throwaway;

use std::path::Path;
use std::time::Duration;

use lemonfiber_manifest::container::{Posture, UserMode, Value};
use lemonfiber_plugin::{Expect, RUN_TIMEOUT};

use super::container::user_of;
use super::installed::Placed;
use super::judging::ran;
use super::recorded::RunResult;
use super::Verdict;
use crate::app::Ctx;
use crate::config::{DEFAULT_ZONE, ZONE_KEY};
use crate::ports::program::{Bound, Ended, Joined, Program, Run, Unran};
use crate::project::entry::{configuration, DROPPED, KEPT, OPERATOR_FALLBACK, PROCESSES, SECURITY};

pub(crate) use throwaway::{
    digest as starting_digest, held as shipped, keep, shipped_at, sourced, tree, unlinked,
    Starting, Throwaway, MOST_BYTES,
};

/// The most of a run's standard output that is read.
pub(crate) const READ_AT_MOST: usize = 64 * 1024;

/// The most of a run's standard output a recording keeps.
pub(crate) const RECORDED_AT_MOST: usize = 1024;

/// The bytes in one mebibyte, which a memory ceiling is declared in.
pub(crate) const MEBIBYTE: i64 = 1024 * 1024;

/// What lemonfiber writes for a service as its time zone and the operator's ids.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Operator {
    /// The time zone.
    pub(crate) zone: String,
    /// The operator's uid and gid.
    pub(crate) ids: (String, String),
}

impl Operator {
    /// What this machine's settings write, each falling back as the entry's does.
    pub(crate) fn of(ctx: &Ctx) -> Self {
        let zone = ctx
            .settings
            .env_file
            .as_deref()
            .and_then(|file| crate::config::store::read(file).ok())
            .and_then(|file| file.get(ZONE_KEY).map(str::trim).map(str::to_owned))
            .filter(|zone| !zone.is_empty())
            .unwrap_or_else(|| DEFAULT_ZONE.to_owned());
        let (uid, gid) = ctx
            .settings
            .service_user
            .or_else(|| {
                crate::app::project::directory(ctx)
                    .as_deref()
                    .and_then(super::adapting::running_as)
            })
            .unwrap_or((OPERATOR_FALLBACK, OPERATOR_FALLBACK));
        let ids = (uid.to_string(), gid.to_string());
        Self { zone, ids }
    }

    /// The operator's uid and gid as numbers, each the fallback user's where it is none.
    fn pair(&self) -> (u32, u32) {
        let id = |text: &str| text.parse().unwrap_or(OPERATOR_FALLBACK);
        (id(&self.ids.0), id(&self.ids.1))
    }

    /// What the entry writes where nothing is set, which every recording is made with so
    /// that one machine's settings never reach a recording another reproduces.
    pub(crate) fn recording() -> Self {
        Self {
            zone: DEFAULT_ZONE.to_owned(),
            ids: (OPERATOR_FALLBACK.to_string(), OPERATOR_FALLBACK.to_string()),
        }
    }
}

/// What a run came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Came {
    /// It exited, having written this.
    Ended(RunResult),
    /// It was still running at its limit, in seconds, and was stopped.
    Overran(u32),
    /// It could not be run, for this reason.
    Unproven(String),
}

/// The seconds a run is given: what it declares, held to the bounds, or the default.
pub(crate) fn limit(run: &lemonfiber_plugin::Run) -> u32 {
    run.timeout_s
        .unwrap_or(RUN_TIMEOUT.default)
        .clamp(RUN_TIMEOUT.min, RUN_TIMEOUT.max)
}

/// What every container lemonfiber makes for the service `placed` records holds,
/// whatever it is made for: its environment, who it runs as, and its posture's limits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Contained {
    /// Its whole environment, as `NAME=value`.
    pub(crate) env: Vec<String>,
    /// Who it runs as, as `uid:gid`, or nothing for the image's own choice.
    pub(crate) user: Option<String>,
    /// What it may not gain once started.
    pub(crate) security_opt: Vec<String>,
    /// The kernel capabilities it starts without.
    pub(crate) cap_drop: Vec<String>,
    /// The kernel capabilities it is given back.
    pub(crate) cap_add: Vec<String>,
    /// How many processes it may hold.
    pub(crate) pids_limit: i64,
    /// Whether its root filesystem is read-only.
    pub(crate) read_only: bool,
    /// Its memory ceiling in bytes, where it has one.
    pub(crate) memory: Option<i64>,
    /// Each device its shape passes in, as `host:container`.
    pub(crate) devices: Vec<String>,
}

/// The container lemonfiber makes for the service `placed` records: the entry's
/// constants, the time zone and the operator's ids as its user mode takes them, and
/// nothing else, under its posture and memory limit, with what its shape grants.
pub(crate) fn contained(placed: &Placed, operator: &Operator) -> Contained {
    let fields = &placed.fields;
    let user = user_of(placed);
    let mut env: Vec<String> = fields
        .env
        .iter()
        .filter_map(|(name, value)| match value {
            Value::Constant(constant) => Some(format!("{name}={}", constant.text())),
            Value::Setting(_) | Value::Url(_) | Value::Secret(_) => None,
        })
        .collect();
    env.push(format!("{ZONE_KEY}={}", operator.zone));
    if let Some(variables) = user.ids_in() {
        env.push(format!("{}={}", variables.uid_env, operator.ids.0));
        env.push(format!("{}={}", variables.gid_env, operator.ids.1));
    }
    let confined = fields.posture == Posture::Confined;
    Contained {
        env,
        user: (user == UserMode::Uid).then(|| format!("{}:{}", operator.ids.0, operator.ids.1)),
        security_opt: SECURITY.map(str::to_owned).to_vec(),
        cap_drop: DROPPED.map(str::to_owned).to_vec(),
        cap_add: if confined {
            Vec::new()
        } else {
            KEPT.into_iter()
                .chain(crate::project::entry::granted(placed.shape))
                .map(str::to_owned)
                .collect()
        },
        pids_limit: i64::from(PROCESSES),
        read_only: confined,
        memory: fields
            .mem_limit_mib
            .map(|mib| i64::from(mib).saturating_mul(MEBIBYTE)),
        devices: crate::project::entry::passed(placed.shape).collect(),
    }
}

/// The container a run of `run` is made in, for the service `placed` records.
pub(crate) fn settled(
    placed: &Placed,
    image: &str,
    run: &lemonfiber_plugin::Run,
    operator: &Operator,
    configured: Option<&Path>,
) -> Run {
    let Contained {
        env,
        user,
        security_opt,
        cap_drop,
        cap_add,
        pids_limit,
        read_only,
        memory,
        devices: _,
    } = contained(placed, operator);
    Run {
        image: image.to_owned(),
        args: run.args.clone(),
        env,
        user,
        security_opt,
        cap_drop,
        cap_add,
        pids_limit,
        read_only,
        memory,
        bound: configured.map(|source| Bound {
            source: source.to_path_buf(),
            target: configuration(&placed.config_path).to_owned(),
            read_only: false,
        }),
        within: Duration::from_secs(u64::from(limit(run))),
        read_at_most: READ_AT_MOST,
        network: Joined::Nothing,
        pull: false,
    }
}

/// The image `placed` pins, by its digest.
pub(crate) fn pinned(placed: &Placed) -> String {
    format!("{}@{}", placed.image, placed.digest)
}

/// Run `run` for the service `placed` records, from the image it pins, with a throwaway
/// copy of its starting files, and say what it came to.
pub(crate) async fn performed(
    program: &dyn Program,
    placed: &Placed,
    asking: Asking<'_>,
    random: &dyn crate::ports::random::Random,
) -> Came {
    performed_from(program, placed, &pinned(placed), asking, random)
        .await
        .0
}

/// What a run is asked as: the run, who it runs as, and the starting files it is given.
pub(crate) struct Asking<'a> {
    /// The run.
    pub(crate) run: &'a lemonfiber_plugin::Run,
    /// Who it runs as.
    pub(crate) operator: &'a Operator,
    /// Where its starting files are copied from, where it has any.
    pub(crate) starting: Option<Starting<'a>>,
    /// Writes the certificate the service serves with into the copy, through no link.
    pub(crate) confined: &'a dyn crate::ports::filesystem::Confined,
}

/// What was made for a run.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Made {
    /// Each secret and certificate's fingerprint.
    pub(crate) values: Vec<String>,
    /// The id of the container it ran in, where one was made.
    pub(crate) container: Option<String>,
}

/// Run a run for the service `placed` records, from `image`, with a throwaway copy of
/// its starting files, and say what it came to, with every value made for the run and the id
/// of the container it ran in, which whatever is written of it is to be scrubbed of.
pub(crate) async fn performed_from(
    program: &dyn Program,
    placed: &Placed,
    image: &str,
    asking: Asking<'_>,
    random: &dyn crate::ports::random::Random,
) -> (Came, Made) {
    let Asking {
        run,
        operator,
        starting,
        confined,
    } = asking;
    let copy = match throwaway::Throwaway::of(starting, random) {
        Ok(copy) => copy,
        Err(why) => return (Came::Unproven(why), Made::default()),
    };
    let mut made = Made {
        values: copy.made().map(str::to_owned).collect(),
        container: None,
    };
    let lent = laid(placed.fields.certificate.clone(), &copy, confined).and_then(|fingerprint| {
        made.values.extend(fingerprint);
        super::adapting::lent_whole(copy.path(), copy.owner(), operator.pair())
    });
    if let Err(why) = lent {
        return (Came::Unproven(why), made);
    }
    let asked = settled(placed, image, run, operator, Some(copy.path()));
    let came = match program.run(&asked).await {
        Ok(ran) => {
            made.container = Some(ran.container);
            match ran.ended {
                Ended::Exited(exit) => Came::Ended(RunResult {
                    exit,
                    stdout_starts_with: String::from_utf8_lossy(&ran.stdout).into_owned(),
                }),
                Ended::Overran => Came::Overran(limit(run)),
            }
        }
        Err(unran) => Came::Unproven(unproven(&unran)),
    };
    (came, made)
}

/// A throwaway certificate and its key written into `copy` where and as the core writes the
/// one the service `placed` records serves with, readable by whoever it runs as, with the
/// fingerprint the certificate is answered by, which the run made; nothing where it serves
/// with none.
pub(crate) fn certified(
    placed: &Placed,
    copy: &Throwaway,
    confined: &dyn crate::ports::filesystem::Confined,
) -> Result<Option<String>, String> {
    laid(
        crate::certificate::declared::served_with(
            &placed.provides,
            placed.fields.certificate.as_ref(),
        ),
        copy,
        confined,
    )
}

/// A throwaway certificate and its key written into `copy` where `laid` says, readable by
/// whoever the service runs as, with the fingerprint the certificate is answered by;
/// nothing where `laid` is nothing.
fn laid(
    laid: Option<lemonfiber_manifest::container::Certificate>,
    copy: &Throwaway,
    confined: &dyn crate::ports::filesystem::Confined,
) -> Result<Option<String>, String> {
    let Some(laid) = laid else {
        return Ok(None);
    };
    let kept = crate::certificate::declared::throwaway(confined, copy.path(), &laid)
        .map_err(|unkept| unkept.to_string())?;
    [&laid.key, &laid.certificate]
        .into_iter()
        .try_for_each(|named| copy.readable(named))?;
    Ok(Some(kept.fingerprint))
}

/// Why a run that could not be made leaves its proof unproven.
fn unproven(unran: &Unran) -> String {
    crate::text::plain(&unran.to_string())
}

/// What a run came to, held to what its proof declares.
pub(crate) fn verdict(came: &Came, expect: &Expect) -> Verdict {
    match came {
        Came::Ended(result) => {
            let faults: Vec<String> = ran(expect, result)
                .into_iter()
                .map(|fault| fault.said)
                .collect();
            if faults.is_empty() {
                Verdict::Passed
            } else {
                Verdict::Failed { faults }
            }
        }
        Came::Overran(seconds) => Verdict::Failed {
            faults: vec![format!(
                "it was still running at its limit of {seconds} seconds, and was stopped"
            )],
        },
        Came::Unproven(why) => Verdict::Unproven { why: why.clone() },
    }
}

/// A run's result as a recording keeps it: its output cut at a character boundary within
/// the most a recording holds.
pub(crate) fn recorded(result: &RunResult) -> RunResult {
    RunResult {
        exit: result.exit,
        stdout_starts_with: cut(&result.stdout_starts_with).to_owned(),
    }
}

/// The beginning of `text` a recording keeps: at most [`RECORDED_AT_MOST`] bytes, cut
/// where a character ends.
pub(crate) fn cut(text: &str) -> &str {
    let mut end = RECORDED_AT_MOST.min(text.len());
    while !text.is_char_boundary(end) {
        end = end.saturating_sub(1);
    }
    text.get(..end).unwrap_or_default()
}

#[cfg(test)]
pub(crate) mod tests;
