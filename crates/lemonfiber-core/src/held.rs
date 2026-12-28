//! A service's own directories, kept with the owner and mode of each file and put back
//! whole or not at all.
//!
//! What goes back stands complete beside what it replaces first, and every directory of an
//! act is then switched by renames, or none is.

pub mod entries;
pub mod returning;
pub mod switching;
