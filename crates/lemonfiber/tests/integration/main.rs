//! The binary driven from outside: what it carries, what it prints, and where a request goes.
//!
//! One binary rather than one per file: each file is a module here, so the
//! suite links once and the shared fakes are compiled once.

mod a_backup_holds_what_the_containers_mount;
mod a_rehearsal_changes_nothing;
mod a_removal_takes_the_jobs_off;
#[cfg(unix)]
mod a_seed_takes_its_turn;
#[cfg(unix)]
mod being_told_to_end_stops_what_was_started;
#[cfg(unix)]
mod being_told_to_end_without_waiting;
mod every_plugin_step_runs_unattended;
mod piped;
mod prompting;
mod publishing;
mod the_app_is_its_commit;
mod what_a_manifest_claims;
mod what_this_binary_carries;
mod where_a_request_goes;
