use super::{is_language, language_code, language_name, ISO_639_1, LANGUAGE_NAMES};

#[test]
fn a_code_and_its_name_name_each_other() {
    assert!(is_language("nl"));
    assert!(!is_language("nld"));
    assert!(!is_language("Dutch"));
    assert_eq!(language_name("nl"), Some("Dutch"));
    assert_eq!(language_name("tw"), Some("Twi"));
    assert_eq!(language_name("xx"), None);
    assert_eq!(language_code("Dutch"), Some("nl"));
    assert_eq!(language_code("Norwegian Bokmål"), Some("nb"));
    assert_eq!(language_code("dutch"), None);
    assert_eq!(language_code("nl"), None);
}

#[test]
fn every_code_and_every_name_is_held_once() {
    assert_eq!(language_name("aa"), Some("Afar"));
    assert_eq!(language_name("zu"), Some("Zulu"));
    for (code, name) in ISO_639_1.into_iter().zip(LANGUAGE_NAMES) {
        assert_eq!(language_code(name), Some(code), "{name}");
        assert_eq!(language_name(code), Some(name), "{code}");
    }
}
