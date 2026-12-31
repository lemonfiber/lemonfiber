use super::Handed;

#[test]
fn what_a_run_is_handed_is_whole_and_never_debugged() {
    let handed = Handed::of(b"HEADER=key".to_vec());
    assert_eq!(handed.bytes(), b"HEADER=key");
    assert_eq!(format!("{handed:?}"), "<withheld>");
}
