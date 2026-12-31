use lemonfiber_fixtures::scratch::Scratch;

use super::{UnprovenCheck, CHECK};
use crate::app::Ctx;
use crate::doctor::{Category, Check, Verdict};
use crate::settings::{everywhere, kept_unsettled, proven, secrets_at, Keeping, Source};

/// The secret replaced.
const REPLACED: &str = "bindery:api-key";

/// The value it was replaced with.
const VALUE: &str = "the-value-in-force";

/// A context whose store holds a secret replaced a moment ago.
fn replaced(tag: &str) -> Ctx {
    let dir = Scratch::new(&format!("unproven-{tag}"));
    let env = dir.join(".env");
    let mut ctx = crate::test_support::a_context().holding(dir).build();
    ctx.settings.env_file = Some(env);
    let keeping = [Keeping {
        name: REPLACED,
        value: VALUE,
        from: Source::Minted,
        at: 1,
    }];
    let store = secrets_at(&ctx).unwrap_or_default();
    let kept = kept_unsettled(
        &store,
        &keeping,
        ctx.seams.random.as_ref(),
        (true, &|_| Ok(())),
    );
    assert!(kept.is_ok(), "{kept:?}");
    ctx
}

/// Why each finding could not be established.
async fn reasons(ctx: &Ctx) -> Vec<String> {
    let check = UnprovenCheck::new(ctx.clone());
    assert_eq!(check.category(), Category::Credentials);
    check
        .run()
        .await
        .into_iter()
        .filter(|one| one.check == CHECK)
        .filter_map(|one| match one.verdict {
            Verdict::Unverified { reason, .. } => Some(reason),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_secret_replaced_is_named_until_it_is_written_and_taken_and_its_value_never_is() {
    let ctx = replaced("named");
    let store = secrets_at(&ctx).unwrap_or_default();

    let begun = reasons(&ctx).await;
    assert!(
        matches!(begun.as_slice(), [one] if one.contains(REPLACED)
            && one.contains("written everywhere") && !one.contains(VALUE)),
        "{begun:?}"
    );

    assert!(everywhere(&store, REPLACED).is_ok());
    let asked = reasons(&ctx).await;
    assert!(
        matches!(asked.as_slice(), [one] if one.contains(REPLACED)
            && one.contains("has not said") && !one.contains(VALUE)),
        "{asked:?}"
    );

    assert!(proven(&store, REPLACED).is_ok());
    assert!(reasons(&ctx).await.is_empty());
}
