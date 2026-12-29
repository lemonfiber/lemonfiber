//! Whether a Fulcio certificate names an identity: its subject, its OIDC issuer, the source
//! repository the build ran in, and that it may sign code.

use x509_parser::prelude::{GeneralName, X509Certificate};

use super::{Identity, ISSUER_V1, ISSUER_V2, SOURCE_REPOSITORY};

/// Whether `certificate` names exactly the issuer, the subject and the source repository
/// `identity` names, and may sign code.
pub(super) fn named(certificate: &X509Certificate<'_>, identity: &Identity) -> Result<(), String> {
    let Identity {
        issuer,
        subject,
        repository,
        ..
    } = identity;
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
    if !subjects.contains(&subject.as_str()) {
        return Err(format!(
            "its certificate was issued to {} rather than to {subject}",
            subjects.join(", ")
        ));
    }
    let issued_by =
        issuer_of(certificate).ok_or("its certificate does not say on whose word it was issued")?;
    if issued_by != *issuer {
        return Err(format!(
            "its certificate was issued on {issued_by}'s word rather than {issuer}'s"
        ));
    }
    let built_in = extension(certificate, SOURCE_REPOSITORY)
        .and_then(utf8_string)
        .ok_or("its certificate does not say which repository the build ran in")?;
    if built_in != repository {
        return Err(format!(
            "its certificate says the build ran in {built_in} rather than {repository}"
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
    extension(certificate, ISSUER_V2)
        .and_then(utf8_string)
        .or_else(|| extension(certificate, ISSUER_V1).and_then(|raw| std::str::from_utf8(raw).ok()))
        .map(str::to_owned)
}

/// The value of the extension `oid` names in `certificate`, where it carries one.
fn extension<'a>(certificate: &'a X509Certificate<'_>, oid: &str) -> Option<&'a [u8]> {
    certificate
        .extensions()
        .iter()
        .find(|one| one.oid.to_id_string() == oid)
        .map(|one| one.value)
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
