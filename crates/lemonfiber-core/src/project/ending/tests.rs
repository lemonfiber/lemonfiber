use super::ending;

#[test]
fn a_service_ends_where_the_last_document_that_says_has_the_engine_leave_it_ended() {
    let project = "services:\n  server:\n    restart: unless-stopped\n  turned:\n    \
                   restart: always\n  back:\n    restart: \"no\"\n  untouched:\n    \
                   restart: always\n";
    let overlay = "services:\n  turned:\n    restart: no\n  back:\n    restart: always\n  \
                   untouched:\n    image: other\n  bare:\n    image: once\n  failing:\n    \
                   restart: on-failure\n  deployed:\n    deploy:\n      restart_policy: {}\n  \
                   deployed-once:\n    deploy:\n      restart_policy:\n        condition: none\n";
    let documents = [project.to_owned(), overlay.to_owned()];

    let ends: Vec<String> = ending(&documents).into_iter().collect();

    assert_eq!(ends, ["bare", "deployed-once", "failing", "turned"]);
    assert!(ending(&["not: [a project".to_owned()]).is_empty());
}
