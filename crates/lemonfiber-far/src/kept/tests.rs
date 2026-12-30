use super::Keeping;
use crate::code::Code;
use crate::fixtures::{Directory, Tested};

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
    let home = Directory::new()?;
    let keeping = Keeping::within(&home.0.join("line"));
    assert!(keeping.joined()?.is_none());
    let first = keeping.join(&code("a", "one"), &lemonfiber_random::Os)?;
    let same = keeping.join(&code("a", "one"), &lemonfiber_random::Os)?;
    assert!(first == same);
    let newer = keeping.join(&code("b", "one"), &lemonfiber_random::Os)?;
    assert!(newer.key == first.key && !newer.taken());
    let elsewhere = keeping.join(&code("c", "two"), &lemonfiber_random::Os)?;
    assert!(elsewhere.key.is_some() && elsewhere.key != first.key);
    assert!(keeping.joined()?.is_some_and(|kept| kept == elsewhere));
    Ok(())
}

#[test]
fn what_is_kept_and_does_not_read_is_not_written_over() -> Tested {
    let home = Directory::new()?;
    std::fs::write(home.0.join("joined.json"), "{")?;
    let keeping = Keeping::within(&home.0);
    assert!(keeping
        .join(&code("a", "one"), &lemonfiber_random::Os)
        .is_err());
    assert_eq!(std::fs::read_to_string(home.0.join("joined.json"))?, "{");
    Ok(())
}
