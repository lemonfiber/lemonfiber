//! The forms a plugin joins, as plain Compose reads them beside the project.

use super::*;

/// Whether plain Compose starts the plugin with the forms that ran last.
fn beside_the_forms(ctx: &Ctx) -> bool {
    let file = stack_of(ctx).join(crate::app::project::WRITTEN[1]);
    std::fs::read_to_string(file)
        .unwrap_or_default()
        .contains("plugin-komga")
}

/// Plain Compose starts a plugin with the forms that ran last where it joins one of them:
/// once it is installed, and once an update has it join another.
#[tokio::test]
async fn a_plugin_starts_under_plain_compose_only_with_a_form_that_ran() {
    for (form, joins_at_once) in [("library", true), ("tv", false)] {
        let runner = Arc::new(Recording::answering(Ok(spoke(""))));
        let name = format!("joining-{form}");
        let ctx = proving(&name, runner, answering(200));
        let mut returning = crate::autostart::run::load(&ctx);
        returning.started(&[form.to_owned()]);
        crate::autostart::run::save(&ctx, &returning);

        assert_eq!(
            counted(installing(&ctx, &source(&name, PROVING)).await),
            Some(1)
        );
        assert_eq!(beside_the_forms(&ctx), joins_at_once, "{form}");

        let moved = next().replace(r#"forms       = ["library"]"#, r#"forms       = ["tv"]"#);
        let done = update(updating(&ctx, &source(&format!("{name}-next"), &moved)).await);
        assert_eq!(done.map(|one| one.install.recorded), Some(true));
        assert_eq!(beside_the_forms(&ctx), !joins_at_once, "{form}");
    }
}
