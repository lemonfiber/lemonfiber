//! The web surface driven from outside, as a client reaches it.
//!
//! One binary rather than one per file: each file is a module here, so the
//! suite links once and the shared fakes are compiled once.

mod acting;
mod contract;
mod door;
mod idle;
mod nothing_is_carried_through;
mod reading;
mod what_a_browsers_key_proves;
mod what_a_choice_of_filler_means;
mod what_a_claim_collects;
mod what_a_claim_opens;
mod what_a_client_is_told_it_may_do;
mod what_a_code_signs_in;
mod what_a_device_key_proves;
mod what_a_disturbing_diagnosis_means;
mod what_a_follow_says;
mod what_a_key_admits;
mod what_a_listener_hears;
mod what_a_listener_hears_of_plugins;
mod what_a_listener_hears_of_settings;
mod what_a_member_is_kept;
mod what_a_member_is_shown;
mod what_a_member_may_ask_for;
mod what_a_mint_takes;
mod what_a_plugin_action_means;
mod what_a_push_endpoint_is;
mod what_a_read_answers;
mod what_a_read_changes;
mod what_a_read_refuses;
mod what_a_rehearsal_answers;
mod what_a_rehearsed_revocation_answers;
mod what_a_renderer_reads;
mod what_a_repair_action_means;
mod what_a_request_meets;
mod what_a_run_reads_after_setup;
mod what_a_running_copy_answers;
mod what_a_searching_trace_means;
mod what_a_service_tells_the_core;
mod what_a_wake_cookie_admits;
mod what_an_action_means;
mod what_an_action_sent_again_means;
mod what_an_agreement_covers;
mod what_an_archive_action_means;
mod what_an_argument_reaches;
mod what_an_export_selects;
mod what_an_invitation_means;
mod what_became_of_a_job;
mod what_connecting_a_media_server_means;
mod what_forgetting_a_job_means;
mod what_guessing_costs;
mod what_releasing_a_job_means;
mod what_renews_a_grant;
mod what_replacing_the_certificate_takes;
mod what_setup_answers;
mod what_the_app_is_served_as;
mod what_the_door_asks;
mod what_the_kept_files_answer;
mod what_the_machine_reads_answer;
mod what_the_settings_answer;
mod what_the_stacks_listener_answers;
mod what_the_stream_says;
mod who_the_stack_admits;
mod whose_job_it_is;

/// The clock and the randomness a test's web surface holds of its own: the ones its
/// context was given, so a test that fixes either for the context fixes it for both.
pub(crate) fn own(ctx: &lemonfiber_core::app::Ctx) -> lemonfiber_api::router::Own {
    lemonfiber_api::router::Own {
        clock: std::sync::Arc::clone(&ctx.seams.clock),
        random: std::sync::Arc::clone(&ctx.seams.random),
    }
}
