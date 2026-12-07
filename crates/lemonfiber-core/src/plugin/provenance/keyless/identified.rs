//! Whether a Fulcio certificate names an identity: its subject, its OIDC issuer, and that
//! it may sign code.

use x509_parser::prelude::{GeneralName, X509Certificate};

use super::{ISSUER_V1, ISSUER_V2};

/// Whether `certificate` names exactly `issuer` and `subject`, and may sign code.
pub(super) fn named(
    certificate: &X509Certificate<'_>,
    issuer: &str,
    subject: &str,
) -> Result<(), String> {
    let subjects: Vec<&str> = certificate
        .subject_alternative_name()
        .ok()
        .flatten()
        .map(|extension| {
            extension
                .value
                .general_names
                .iter()
                .filter_map(|name| match name {
                    GeneralName::URI(uri) | GeneralName::RFC822Name(uri) => Some(*uri),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();
    if !subjects.contains(&subject) {
        return Err(format!(
            "its certificate was issued to {} rather than to {subject}",
            subjects.join(", ")
        ));
    }
    let issued_by =
        issuer_of(certificate).ok_or("its certificate does not say on whose word it was issued")?;
    if issued_by != issuer {
        return Err(format!(
            "its certificate was issued on {issued_by}'s word rather than {issuer}'s"
        ));
    }
    let signs_code = certificate
        .extended_key_usage()
        .ok()
        .flatten()
        .is_some_and(|usage| usage.value.code_signing);
    if signs_code {
        Ok(())
    } else {
        Err("its certificate is not one for signing code".to_owned())
    }
}

/// The OIDC issuer a Fulcio certificate names.
fn issuer_of(certificate: &X509Certificate<'_>) -> Option<String> {
    let extension = |oid: &str| {
        certificate
            .extensions()
            .iter()
            .find(|one| one.oid.to_id_string() == oid)
            .map(|one| one.value)
    };
    extension(ISSUER_V2)
        .and_then(utf8_string)
        .or_else(|| extension(ISSUER_V1).and_then(|raw| std::str::from_utf8(raw).ok()))
        .map(str::to_owned)
}

/// The text of a DER `UTF8String`.
pub(super) fn utf8_string(der: &[u8]) -> Option<&str> {
    let (&tag, rest) = der.split_first()?;
    if tag != 0x0c {
        return None;
    }
    let (&first, rest) = rest.split_first()?;
    let (length, rest) = match first {
        short @ 0..=0x7f => (usize::from(short), rest),
        0x81 => {
            let (&long, rest) = rest.split_first()?;
            (usize::from(long), rest)
        }
        0x82 => {
            let (bytes, rest) = rest.split_at_checked(2)?;
            let wide = <[u8; 2]>::try_from(bytes).ok()?;
            (usize::from(u16::from_be_bytes(wide)), rest)
        }
        _ => return None,
    };
    if rest.len() != length {
        return None;
    }
    std::str::from_utf8(rest).ok()
}
