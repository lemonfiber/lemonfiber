use super::Raced;
use lemonfiber_ports::process::Runner as _;

/// The words of a command line.
fn words(line: &str) -> Vec<String> {
    line.split(' ').map(str::to_owned).collect()
}

#[tokio::test]
async fn git_runs_as_it_is_and_whoever_meddles_does_so_after_each_fetch() {
    let raced = Raced::from("/nowhere/at/all".into(), Some(1000), |at| {
        at.ends_with("checkout")
    });

    let version = raced.run(&words("git --version")).await;
    assert!(version.is_ok_and(|ended| ended.status == Some(0)));
    assert!(raced.outcome().is_empty());

    let other = raced.run(&words("compose up")).await;
    assert!(other.is_ok_and(|ended| ended.status == Some(0)));

    for at in ["/nowhere/checkout", "/nowhere/other"] {
        let fetched = raced
            .run(&words(&format!("git -C {at} fetch origin")))
            .await;
        assert!(fetched.is_ok_and(|ended| ended.status != Some(0)), "{at}");
    }
    assert_eq!(raced.outcome(), [(false, true), (false, false)]);
}
