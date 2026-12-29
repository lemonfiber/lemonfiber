//! The reads of the household: who is in it and what each has asked for, and what a
//! member holds, watches, may watch live and may still ask for.

/// Who is in the household, what each may watch, and what each has asked for.
///
/// The path keeps the name it was published under. What it answers with is described
/// by the contract rather than by the path, and a published path renamed outruns its
/// own redirect.
pub const REQUESTS: &str = "/api/requests";

/// What one member can watch, as the media server answers it for them.
///
/// Beside the requests read rather than folded into it because they are different
/// questions — that one is what the household has *asked for*, this is what is already
/// here. One member at a time, and never all of them: the server applies that account's
/// age limit, blocked kinds and library access before it answers, so a single shelf for
/// everybody would be wrong for whoever it was not read as.
pub const HELD: &str = "/api/held";

/// What the media server is playing now: every session for the operator, and a
/// member's own for a member.
pub const PLAYING: &str = "/api/playing";

/// What one title on a member's shelf is, with where it and each of its episodes is
/// served at the guarded front door.
///
/// Served at its own route, because the title is named in the path rather than in the
/// query; held to every rule the other reads are.
pub const TITLE: &str = "/api/held/{id}";

/// A title's poster, as the member whose shelf holds it may see it.
pub const POSTER: &str = "/api/held/{id}/poster";

/// A title's backdrop, as the member whose shelf holds it may see it.
pub const BACKDROP: &str = "/api/held/{id}/backdrop";

/// What a member was part-way through, and how far, most recent first.
pub const WATCHING: &str = "/api/watching";

/// The live TV channels a member may watch, each with the programme on it now.
///
/// Read as the member, so a channel whose programme now is outside their limits is left
/// out and a member whose account may not watch live TV is answered none.
pub const CHANNELS: &str = "/api/channels";

/// The live TV channels a member may watch with their programmes across the guide window,
/// read as the member, so whatever is outside their limits is left out.
pub const GUIDE: &str = "/api/guide";

/// One page of a member's search for titles the house does not hold yet, under their
/// limits.
///
/// Named for what it answers rather than for searching: what a member is shown is what
/// they may ask for, and a title outside their limits is never on it at all.
pub const ASKABLE: &str = "/api/askable";

/// Which kinds a member may ask for now, each with the units it is asked for in.
pub const ASKABLE_KINDS: &str = "/api/askable/kinds";

/// The poster of a title a member's search found, fetched by the core and handed to that
/// member alone, so their client never reaches the catalogue.
pub const ASKABLE_POSTER: &str = "/api/askable/{id}/poster";

/// The cover of an ask for music or books the core keeps, named by its reference, fetched
/// by the core and handed to the member who made it or to whoever runs the house.
pub const REQUEST_POSTER: &str = "/api/requests/{reference}/poster";
