use super::TokenHash;

#[test]
fn a_hash_is_equal_only_to_the_hash_of_the_same_token() {
    assert_eq!(TokenHash::of("ana-token"), TokenHash::of("ana-token"));
    assert_ne!(TokenHash::of("ana-token"), TokenHash::of("ana-tokem"));
    assert_ne!(TokenHash::of("ana-token"), TokenHash(String::new()));
}
