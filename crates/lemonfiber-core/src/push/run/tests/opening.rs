//! A wake opened as a phone opens it, written from RFC 8188 and RFC 8291 apart from what
//! encrypts one.

use ring::agreement::{self, ECDH_P256, EphemeralPrivateKey, UnparsedPublicKey};
use ring::{aead, hkdf};

/// The delimiter that ends the last record, and so the padding.
const LAST_RECORD: u8 = 2;

/// A length asked of the key derivation.
struct Long(usize);

impl hkdf::KeyType for Long {
    fn len(&self) -> usize {
        self.0
    }
}

/// `long` bytes derived as the phone derives them.
fn derived(salt: &[u8], keying: &[u8], info: &[u8], long: usize) -> Vec<u8> {
    let mut out = vec![0; long];
    let filled = hkdf::Salt::new(hkdf::HKDF_SHA256, salt)
        .extract(keying)
        .expand(&[info], Long(long))
        .and_then(|expanded| expanded.fill(&mut out));
    assert!(filled.is_ok());
    out
}

/// What a phone holding `phone`, whose public half is `public`, and `secret` reads of
/// `coded`, where it opens and ends its last record as the coding has it.
pub(super) fn opened(
    phone: EphemeralPrivateKey,
    public: &[u8],
    secret: &[u8],
    coded: &[u8],
) -> Option<Vec<u8>> {
    let salt = coded.get(..16)?;
    let ours = coded.get(21..86)?;
    let shared = agreement::agree_ephemeral(
        phone,
        &UnparsedPublicKey::new(&ECDH_P256, ours),
        <[u8]>::to_vec,
    )
    .ok()?;
    let info = [b"WebPush: info\0".as_slice(), public, ours].concat();
    let keying = derived(secret, &shared, &info, 32);
    let key = derived(salt, &keying, b"Content-Encoding: aes128gcm\0", 16);
    let nonce: [u8; 12] = derived(salt, &keying, b"Content-Encoding: nonce\0", 12)
        .try_into()
        .ok()?;
    let mut body = coded.get(86..)?.to_vec();
    let opening = aead::LessSafeKey::new(aead::UnboundKey::new(&aead::AES_128_GCM, &key).ok()?);
    let opened = opening
        .open_in_place(
            aead::Nonce::assume_unique_for_key(nonce),
            aead::Aad::empty(),
            &mut body,
        )
        .ok()?;
    let (&last, message) = opened.split_last()?;
    (last == LAST_RECORD).then(|| message.to_vec())
}
