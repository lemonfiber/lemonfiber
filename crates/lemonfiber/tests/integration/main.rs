//! The binary driven from outside: what it carries, what it prints, and where a request goes.
//!
//! One binary rather than one per file: each file is a module here, so the
//! suite links once and the shared fakes are compiled once.

mod a_backup_holds_what_the_containers_mount;
mod a_backup_keeps_who_owns_each_file;
mod a_rehearsal_changes_nothing;
mod a_removal_takes_the_jobs_off;
mod a_removal_without_a_backup;
mod a_restore_backs_up_what_it_replaces;
mod a_restore_leaves_out_what_was_taken_away;
mod a_restore_over_an_update_that_was_cut_off;
mod every_plugin_step_runs_unattended;
mod laid_out;
mod piped;
mod prompting;
mod publishing;
mod the_app_is_its_commit;
mod what_a_manifest_claims;
mod what_this_binary_carries;
mod where_a_request_goes;
