//! Reading the categories an indexer serves out of its `t=caps` answer.

use super::read;

/// A `t=caps` answer as a Newznab indexer gives it: two categories, one with two
/// subcategories, and a subcategory named again under the other.
const CAPS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<caps>
  <server title="An indexer" />
  <searching><search available="yes" supportedParams="q" /></searching>
  <categories>
    <category id="2000" name="Movies">
      <subcat id="2040" name="HD" />
      <subcat id='2045' name="UHD"/>
    </category>
    <category name="TV" id="5000">
      <subcat id="2040" name="HD again" />
    </category>
  </categories>
</caps>"#;

#[test]
fn every_category_and_subcategory_a_caps_answer_names_is_read_once() {
    assert_eq!(read(200, CAPS), Ok(vec![2000, 2040, 2045, 5000]));
}

#[test]
fn an_attribute_ending_in_id_is_not_read_as_the_id() {
    let caps = r#"<caps><categories><category guid="7" id="3000" /></categories></caps>"#;
    assert_eq!(read(200, caps), Ok(vec![3000]));
}

#[test]
fn an_indexer_refusing_the_key_hands_nothing_and_says_why() {
    let refused = r#"<error code="100" description="Incorrect user credentials"/>"#;
    let why = read(200, refused).err().unwrap_or_default();
    assert!(why.contains("100: Incorrect user credentials"), "{why}");
}

#[test]
fn an_answer_that_is_not_its_categories_hands_nothing() {
    for (status, body) in [
        (500, CAPS),
        (200, "<html>sign in</html>"),
        (200, "<caps><categories></categories></caps>"),
        (200, r#"<caps><category id="movies" /></caps>"#),
    ] {
        assert!(read(status, body).is_err(), "{status} {body}");
    }
}
