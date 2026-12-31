use super::Presenting;
use crate::tests::fixtures::{certified, Tested};

#[test]
fn a_certificate_is_not_presented_with_the_key_of_another() -> Tested {
    let ((certificate, key), (_, other)) = (certified()?, certified()?);
    let refused = Presenting::with(certificate.clone(), other).err();
    assert!(refused.is_some_and(|why| why.contains("cannot be presented")));
    assert!(Presenting::with(certificate, key).is_ok());
    Ok(())
}
