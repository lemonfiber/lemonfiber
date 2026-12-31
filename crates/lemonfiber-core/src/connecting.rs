//! Connecting a server the operator runs themselves in the place of one lemonfiber would.
//!
//! Nothing in the house changes, and nothing is written at that server, until it was proved:
//! that it answers from this computer, from inside the stack and at the address the
//! household opens, that those are one server, and that its release is one the service's
//! manifest says it is connected at. A proof reads one path the manifest names, to which
//! nothing of lemonfiber's is sent.

pub(crate) mod address;
pub(crate) mod folders;
pub(crate) mod proving;
pub(crate) mod refusing;
pub(crate) mod run;
pub(crate) mod stating;

use crate::error::codes::{connect, seed};
use crate::error::Code;

/// An address as an operator gives one, for an example of it.
pub const EXAMPLE_ADDRESS: &str = "http://192.168.1.20:8096";

/// Every refusal of connecting such a server, and of an act left to whoever runs it.
pub const REFUSALS: [Code; 32] = [
    seed::SERVICE_LEFT_TO_OPERATOR,
    connect::NOT_AN_ADDRESS,
    connect::THIS_COMPUTER_ALONE,
    connect::UNREACHED,
    connect::NOT_SUCH_A_SERVER,
    connect::CERTIFICATE_UNKNOWN,
    connect::NOT_ONE_SERVER,
    connect::RELEASE_TOO_OLD,
    connect::RELEASE_UNPROVEN,
    connect::UNENCRYPTED,
    connect::NOT_A_DIGEST,
    connect::OWN_SERVER_NOT_OFFERED,
    connect::FILLER_SILENT,
    connect::ALREADY_CONNECTED,
    connect::NOT_CONNECTED,
    connect::NOT_STANDING,
    connect::NAMES_TAKEN,
    connect::NO_RANDOMNESS,
    connect::OWN_SERVER_NOT_SET_UP,
    connect::NOT_ANSWERING_TO_LEAVE,
    connect::NOT_MADE_FOR,
    connect::OUR_OWN,
    connect::REQUESTS_IN_USE,
    connect::ENGINE_REFUSES,
    connect::NOT_A_FOLDER,
    connect::START_OVER_UNAGREED,
    connect::NOTHING_STARTS_OVER,
    connect::NOT_STARTED_OVER,
    connect::THERE_STILL,
    connect::DECLINE_TOO_OLD,
    connect::CREDENTIAL_BESIDE,
    connect::OURS_NOT_BACK,
];
