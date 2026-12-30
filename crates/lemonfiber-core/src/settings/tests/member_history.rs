use super::changing::{asked, change, machine, running};
use crate::settings::own::{MEMBER_HISTORY, MEMBER_HISTORY_NOTE};

/// The answer before the yes and the one after it both say what cleanup can no longer do.
#[tokio::test]
async fn turning_members_history_off_says_what_it_costs_cleanup_before_and_after_the_yes() {
    let machine = machine("member-history-noted", running(&[]));
    let costs = |change: &crate::model::SettingChange| {
        change
            .settings
            .iter()
            .map(|one| one.consequence.clone())
            .collect::<Vec<_>>()
    };
    let said = vec![Some(MEMBER_HISTORY_NOTE.to_owned())];

    let offered = change(asked(&machine.ctx, MEMBER_HISTORY, Some("off"), None).await);
    let offered = offered
        .as_ref()
        .map(|one| (one.applied, costs(one), one.agreement.clone()));
    let agreement = offered.as_ref().map(|one| one.2.clone());
    assert_eq!(
        offered.map(|one| (one.0, one.1)),
        Some((false, said.clone()))
    );
    assert!(crate::settings::member_history(&machine.ctx));

    let agreement = agreement.as_deref();
    let applied = change(asked(&machine.ctx, MEMBER_HISTORY, Some("off"), agreement).await);
    assert_eq!(
        applied.map(|one| (one.applied, costs(&one))),
        Some((true, said))
    );
    assert!(!crate::settings::member_history(&machine.ctx));

    let back = change(asked(&machine.ctx, MEMBER_HISTORY, Some("on"), None).await);
    assert_eq!(back.as_ref().map(costs), Some(vec![None]));
}
