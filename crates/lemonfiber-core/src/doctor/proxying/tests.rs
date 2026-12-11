use super::{ProxyCheck, CHECK};
use crate::doctor::{Check, Verdict};

async fn said(check: ProxyCheck) -> Vec<(String, Verdict)> {
    check
        .run()
        .await
        .into_iter()
        .map(|finding| (finding.check, finding.verdict))
        .collect()
}

#[tokio::test]
async fn a_proxy_with_no_domain_recorded_says_its_own_ports_wait_for_one_as_information() {
    let findings = said(ProxyCheck::new(Some("caddy".to_owned()), false)).await;

    assert_eq!(
        findings,
        [(
            CHECK.to_owned(),
            Verdict::Pass {
                note: Some(
                    "caddy publishes only the port of each service it alone fronts; its own \
                     ports stay unpublished until a domain is recorded, with lemonfiber settings \
                     set domain=<domain>"
                        .to_owned()
                )
            }
        )]
    );
}

#[tokio::test]
async fn a_proxy_with_a_domain_recorded_publishes_its_own_ports() {
    let findings = said(ProxyCheck::new(Some("caddy".to_owned()), true)).await;

    assert_eq!(
        findings,
        [(
            CHECK.to_owned(),
            Verdict::Pass {
                note: Some(
                    "caddy publishes its own ports for the names under the domain recorded"
                        .to_owned()
                )
            }
        )]
    );
}

#[tokio::test]
async fn no_proxy_is_skipped() {
    let findings = said(ProxyCheck::new(None, false)).await;

    assert!(matches!(
        findings.as_slice(),
        [(check, Verdict::Skipped { .. })] if check == CHECK
    ));
}
