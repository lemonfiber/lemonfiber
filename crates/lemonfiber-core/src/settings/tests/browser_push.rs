use super::changing::{asked, change, machine, running};
use crate::settings::own::{refusal, BROWSER_PUSH, BROWSER_PUSH_NOTE};

#[test]
fn browser_waking_is_a_core_switch_off_where_nothing_is_recorded() {
    let machine = machine("browser-push-unset", running(&[]));

    assert!(crate::settings::own::is_core(BROWSER_PUSH));
    assert_eq!(refusal(BROWSER_PUSH, "on"), None);
    assert!(refusal(BROWSER_PUSH, "sometimes").is_some_and(|said| said.starts_with(BROWSER_PUSH)));
    assert!(!crate::settings::browser_push(&machine.ctx));
}

#[tokio::test]
async fn switching_browser_waking_on_says_it_leaves_the_self_hosted_posture_and_off_says_nothing() {
    let machine = machine("browser-push-noted", running(&[]));
    let noted = |value| {
        let machine = &machine;
        async move {
            change(asked(&machine.ctx, BROWSER_PUSH, Some(value), None).await)
                .iter()
                .flat_map(|change| &change.settings)
                .map(|one| one.consequence.clone())
                .collect::<Vec<_>>()
        }
    };

    assert_eq!(noted("on").await, vec![Some(BROWSER_PUSH_NOTE.to_owned())]);
    assert!(noted("off").await.iter().all(Option::is_none));
}
