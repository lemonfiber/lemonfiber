use lemonfiber_fixtures::ports::Chance;
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_random::Os;

use super::Keeping;
use crate::code::Code;
use crate::tests::fixtures::Tested;

fn code(secret: &str, certificate: &str) -> Code {
    Code {
        stack: "192.0.2.4:8921".to_owned(),
        certificate: certificate.to_owned(),
        server: "localhost:8096".to_owned(),
        secret: secret.to_owned(),
    }
}

#[test]
fn another_command_of_the_same_stack_keeps_the_key_and_of_another_does_not() -> Tested {
    let home = Scratch::new("home");
    let keeping = Keeping::within(&home.join("line"));
    assert!(keeping.joined()?.is_none());
    let first = keeping.join(&code("a", "one"), &Os)?;
    let same = keeping.join(&code("a", "one"), &Os)?;
    assert!(first == same);
    let newer = keeping.join(&code("b", "one"), &Os)?;
    assert!(newer.key == first.key && !newer.taken());
    let elsewhere = keeping.join(&code("c", "two"), &Os)?;
    assert!(elsewhere.key.is_some() && elsewhere.key != first.key);
    assert!(keeping.joined()?.is_some_and(|kept| kept == elsewhere));
    Ok(())
}

#[test]
fn what_is_kept_and_does_not_read_is_not_written_over() -> Tested {
    let home = Scratch::new("home");
    let at = home.join("joined.json");
    std::fs::write(&at, "{")?;
    let keeping = Keeping::within(&home);
    assert!(keeping.join(&code("a", "one"), &Os).is_err());
    assert_eq!(std::fs::read_to_string(&at)?, "{");

    std::fs::remove_file(&at)?;
    std::fs::create_dir(&at)?;
    assert!(keeping.joined().is_err());
    Ok(())
}

#[test]
fn nothing_is_joined_where_no_key_can_be_made() -> Tested {
    let home = Scratch::new("home");
    let keeping = Keeping::within(&home);
    let refused = keeping.join(&code("a", "one"), &Chance::exactly(None));
    assert!(refused.is_err());
    assert!(keeping.joined()?.is_none());
    Ok(())
}
