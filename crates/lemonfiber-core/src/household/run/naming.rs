//! What the things in this report are called, and what it says where a name will not read.
//!
//! The tables a member's line is said in, and the two reads that fill them. One module
//! because they are one decision made in several places: each is read once for the whole
//! household rather than once per member, and each costs the report names and never
//! contents when it will not read. Apart, that second half is several places for the same
//! rule to be forgotten in.

use std::collections::BTreeMap;

use futures_util::future::join_all;

use crate::app::targets::open_video_curators;
use crate::app::Ctx;
use crate::asking::Reasons;
use crate::model::{MemberAccess, Restriction};
use crate::ports::media::Kind;
use crate::ports::service::{Access, Certificate, CuratorId, HouseholdRequest};
use crate::quality::Selection;

use super::allowance;

/// The two tables the media server names things in, read once for the whole household.
///
/// One read each rather than one per member: what a library is called and what a
/// certificate is called are the same answers for everybody in the house. Each failure
/// costs its own names and nothing else — a library list that will not read leaves access
/// named by the server's own identifiers, and a rating table that will not read leaves an
/// age limit named from this program's own mapping rather than from the certificates this
/// household already recognises — so each says so rather than quietly reading as absent.
pub(super) async fn named_by_the_server(
    server: &dyn crate::ports::service::Household,
    findings: &mut Vec<crate::error::household::Obstacle>,
) -> (BTreeMap<String, String>, Vec<Certificate>) {
    let libraries = if let Ok(held) = server.libraries().await {
        held.into_iter()
            .map(|library| (library.id, library.name))
            .collect()
    } else {
        findings.push(crate::error::household::Obstacle::new(
            crate::error::codes::play::SERVER_SILENT,
            "the media server's libraries could not be read, so access limited to \
             some of them names them by the server's own identifiers",
        ));
        BTreeMap::new()
    };
    let certificates = server.ratings().await.unwrap_or_default();
    if certificates.is_empty() {
        findings.push(crate::error::household::Obstacle::new(
            crate::error::codes::play::SERVER_SILENT,
            "the media server's own ratings could not be read, so an age limit is named \
             from lemonfiber's own mapping rather than from this household's certificates",
        ));
    }
    (libraries, certificates)
}

/// The tables every member's line is said in, gathered so the assembly takes one of
/// them rather than four.
///
/// Read once for the whole household and used once per member: what a library is
/// called, what an item is called, what a certificate is called and what somebody may
/// ask for are the same four answers for everybody in the house.
pub(super) struct Naming<'a> {
    /// Library identifier to the name the operator gave it.
    pub(super) libraries: &'a BTreeMap<String, String>,
    /// The title each curator knows its items by, and the year it says each came out.
    pub(super) titles: &'a BTreeMap<(Kind, CuratorId), Titled>,
    /// The title the request service names each request no curator holds yet by, keyed
    /// by the request.
    pub(super) unheld: &'a BTreeMap<i64, Titled>,
    /// The media server's own certificates, in the operator's country.
    pub(super) certificates: &'a [Certificate],
    /// Whether each member's requests arrive unseen, how much of their period is
    /// spent, and what the household is under where nobody chose otherwise.
    pub(super) asked: &'a allowance::Asked,
    /// The quality in force, which is what an estimate of a request's cost turns on.
    pub(super) quality: &'a Selection,
    /// Now, against which a request that is waiting is measured.
    pub(super) now: crate::instant::Instant,
    /// Why each request that was turned down from here was turned down. The request
    /// service keeps none, so this is the only place the words survive.
    pub(super) reasons: &'a Reasons,
    /// How many days a request may wait here before it is closed unanswered, where the
    /// household has arranged that at all.
    ///
    /// Carried into the reading because it changes what is *true* of every request still
    /// waiting, and both halves of this say so: the reminder to the operator names the
    /// period and what runs it, and the message a member is handed stops promising that
    /// nothing ends their wait. Nothing where nobody arranged one, which is what every
    /// household is under until somebody says otherwise.
    pub(super) expiring: Option<u32>,
    /// Whether the disk has no room left, which refuses an acquisition in the disk's
    /// own words and is a different answer from anybody's limit.
    pub(super) no_room: bool,
    /// Whether this machine is running the clock that closes what nobody rules on.
    ///
    /// Carried for one sentence, and it is the sentence this reading would otherwise
    /// get wrong in whichever direction the machine happened to be in: a reminder
    /// naming a period and saying nothing runs it, on a machine that is running it, is
    /// as misleading as one implying a background that is not there.
    pub(super) hosted: bool,
    /// The invitations that have run out, by the account's id.
    pub(super) expired: &'a std::collections::BTreeSet<String>,
    /// The invitations their person declined, by the account's id.
    pub(super) declined: &'a std::collections::BTreeSet<String>,
}

/// The title each curator knows its items by, keyed by the service and the id the request
/// service hands over — the exact-id join a request is named through, and the second
/// value saying whether every library actually answered.
///
/// A library that will not read costs names, not the view: the requests still report where
/// they stand, and the gap is surfaced rather than left to look like unnamed items.
pub(super) async fn library_titles(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
) -> (BTreeMap<(Kind, CuratorId), Titled>, bool) {
    let mut titles = BTreeMap::new();
    let mut named = true;
    for curator in open_video_curators(ctx, manifest).await {
        match curator.service.library(curator.kind.into()).await {
            Ok(items) => titles.extend(items.into_iter().map(|item| {
                let item_named = Titled {
                    title: item.title,
                    year: item.year,
                };
                ((curator.kind, item.id), item_named)
            })),
            Err(_) => named = false,
        }
    }
    (titles, named)
}

/// The same access, with the libraries said in the words the operator gave them.
///
/// An identifier the library list did not name is kept as it is rather than dropped: a
/// library missing from the list is still a library this member can watch, and showing
/// nothing there would read as access they do not have.
pub(super) fn named_access(
    access: &Access,
    naming: &Naming<'_>,
    approves_own: Option<bool>,
) -> MemberAccess {
    let mut said = MemberAccess {
        every_library: access.every_library,
        libraries: access
            .libraries
            .iter()
            .map(|id| naming.libraries.get(id).unwrap_or(id).clone())
            .collect(),
        age_limit: access.age_limit,
        rated: access
            .age_limit
            .map(|age| crate::rating::rated(naming.certificates, age)),
        unrated: access.unrated,
        restriction: Restriction::Unrestricted,
        administrator: access.administrator,
        disabled: access.disabled,
    };
    // Settled last because it is read off the rest of the shape: what somebody is held
    // to is both halves of their access taken together with what a second service says
    // they may ask for.
    said.restriction = Restriction::of(&said, approves_own);
    said
}

/// What one curator calls an item, and the year it says the item came out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Titled {
    /// The title, as a person would name it.
    pub(super) title: String,
    /// The year it came out, where the curator knows one.
    pub(super) year: Option<u16>,
}

/// The title the request service names each request by that no curator holds yet,
/// keyed by the request, where the request carries the id the service finds its title
/// by.
///
/// A request awaiting approval has been handed to no curator, so no library can name it,
/// and a request nobody can name is one nobody can rule on. One look-up per title asked
/// for, made together, and the media server's country is read only when there is one to
/// make; a look-up that does not answer costs its requests their name and nothing else.
pub(super) async fn unheld_titles(
    reached: Option<&crate::app::targets::HouseholdAccess>,
    server: &dyn crate::ports::service::Household,
    requests: &[HouseholdRequest],
    titles: &BTreeMap<(Kind, CuratorId), Titled>,
) -> BTreeMap<i64, Titled> {
    let Some(access) = reached else {
        return BTreeMap::new();
    };
    let mut wanted: BTreeMap<(Kind, &str), Vec<i64>> = BTreeMap::new();
    for request in requests
        .iter()
        .filter(|request| titled(request, titles).is_none())
    {
        if let (Some(kind), Some(id)) = (request.kind, request.title_id.as_deref()) {
            wanted.entry((kind, id)).or_default().push(request.id);
        }
    }
    if wanted.is_empty() {
        return BTreeMap::new();
    }
    let region = server.country().await.ok().flatten().unwrap_or_default();
    let region = region.as_str();
    let found = join_all(wanted.into_iter().map(|((kind, id), asked)| async move {
        let detail = access
            .requests
            .detail(kind, id, region)
            .await
            .ok()
            .flatten();
        let named = detail.and_then(|detail| {
            Some(Titled {
                title: detail.title?,
                year: detail.year,
            })
        });
        (asked, named)
    }))
    .await;
    let mut named = BTreeMap::new();
    for (asked, one) in found {
        if let Some(one) = one {
            named.extend(asked.into_iter().map(|request| (request, one.clone())));
        }
    }
    named
}

/// What a request is called and when it came out, where the curator filing it has been told
/// about it and its library could be read. Nothing otherwise, and nothing is invented: a
/// request still awaiting approval is named by [`unheld_titles`] instead.
pub(super) fn titled<'a>(
    request: &HouseholdRequest,
    titles: &'a BTreeMap<(Kind, CuratorId), Titled>,
) -> Option<&'a Titled> {
    let kind = request.kind?;
    let item = request.item?;
    titles.get(&(kind, CuratorId::from(item)))
}
