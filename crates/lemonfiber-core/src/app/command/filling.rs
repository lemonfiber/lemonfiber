//! What is being asked about the stack's wiring.
//!
//! Its own value beside the other request shapes, for the reason each of those is:
//! the read and the one verb are two things asked of one subject, and a dispatcher
//! that split them at the top would put the listing and the change in different
//! parts of the same list.

/// Reading what reaches what, or changing one of those links.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Linking {
    /// Say what this stack wires to what, and how each link was settled.
    Read,
    /// Choose which service fills a capability.
    Fill(Filling),
    /// Read or change which media server of the operator's own stands in the place of the
    /// one here.
    Own(Owning),
}

/// What is asked about a media server the operator runs themselves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Owning {
    /// How it stands.
    Read,
    /// Prove one, and connect it once the operator agreed.
    Connect(Connecting),
    /// Prove the connected one at another address, and reach it there once the operator agreed.
    Move(Connecting),
    /// Ask whether its owner approved the code, or sign in once in its place.
    LetIn(Option<SigningIn>),
    /// Record the path it knows the stack's media folder under, and ask it there.
    Folder(String),
    /// Take back out what lemonfiber made there and leave it, once the operator agreed; one
    /// that has not let lemonfiber in yet is left at once.
    Disconnect(Leaving),
}

/// How the connected server is left.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Leaving {
    /// The people whose accounts go with the connection; everybody else keeps theirs.
    pub remove: Vec<String>,
    /// Whether the connection ends though something lemonfiber made is there still, everything
    /// where the server does not answer.
    pub forget: bool,
    /// The offer being answered, as the reading that named it did; without one, what would
    /// be taken out is said and nothing is changed.
    pub agreement: Option<String>,
    /// Whether the operator agreed that the request service starts over, which is asked apart
    /// from the offer where one does.
    pub agree_start_over: bool,
}

/// The server to connect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Connecting {
    /// Its address, as the operator gave it.
    pub address: String,
    /// The address the household opens, where it is another.
    pub household: Option<String>,
    /// The SHA-256 of its certificate the operator agreed to, where they did.
    pub certificate: Option<String>,
    /// The offer being answered, as the reading that named it did; without one, what would
    /// be made there is said and nothing is made.
    pub agreement: Option<String>,
    /// Whether the operator agreed that the request service starts over, which is asked apart
    /// from the offer where one does.
    pub agree_start_over: bool,
}

/// One sign-in at the server by its owner, of which nothing is kept.
#[derive(Clone, PartialEq, Eq)]
pub struct SigningIn {
    /// The name of their account.
    pub name: String,
    /// Its password.
    pub password: String,
}

impl std::fmt::Debug for SigningIn {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("SigningIn").finish_non_exhaustive()
    }
}

/// One capability, and the service chosen to fill it.
///
/// The whole of what substituting takes. There is nothing here about *which* service
/// is being replaced, deliberately: a link asks for a capability and what answers it
/// is a setting, so naming the outgoing service would be asking the operator for a
/// fact lemonfiber already holds — and one they could get wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filling {
    /// The capability whose filler changes.
    pub capability: String,
    /// The service to fill it.
    pub service: String,
    /// What the operator says about the choice, where they say anything.
    pub reason: Option<String>,
    /// The offer being answered, as the reading of this choice named it.
    ///
    /// Nothing is the reading itself: what the choice would come to, with the name it
    /// goes by, and nothing written. There is no bare yes, so the only way to the
    /// change is through a run that said what it would cost.
    pub agreement: Option<String>,
}
