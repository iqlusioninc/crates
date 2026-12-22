//! Ed25519 keys.

use super::{ALGORITHM_OID, Signature, VerifyingKey};
use crate::{Error, Result};
use alloc::boxed::Box;
use core::fmt;
use signature::Signer;

/// Ed25519 signing key.
pub struct SigningKey {
    inner: Box<dyn Ed25519Signer + Send + Sync>,
}

impl SigningKey {
    /// Initialize from a provided signer object.
    ///
    /// Use [`SigningKey::from_bytes`] to initialize from a raw private key.
    pub fn new(signer: Box<dyn Ed25519Signer + Send + Sync>) -> Self {
        Self { inner: signer }
    }

    /// Initialize from a raw scalar value (big endian).
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        let signing_key = ed25519_dalek::SigningKey::try_from(bytes).map_err(|_| Error::Parse)?;
        Ok(Self::new(Box::new(signing_key)))
    }

    /// Get the verifying key that corresponds to this signing key.
    pub fn verifying_key(&self) -> VerifyingKey {
        self.inner.verifying_key()
    }
}

// TODO(tarcieri): use upstream decoder from `ed25519` crate.
// See: https://docs.rs/ed25519/latest/ed25519/pkcs8/struct.KeypairBytes.html
impl TryFrom<pkcs8::PrivateKeyInfoRef<'_>> for SigningKey {
    type Error = pkcs8::Error;

    fn try_from(private_key: pkcs8::PrivateKeyInfoRef<'_>) -> pkcs8::Result<Self> {
        private_key.algorithm.assert_algorithm_oid(ALGORITHM_OID)?;

        if private_key.algorithm.parameters.is_some() {
            return Err(pkcs8::Error::ParametersMalformed);
        }

        Self::from_bytes(private_key.private_key.as_bytes())
            .map_err(|_| pkcs8::KeyError::Invalid.into())
    }
}

#[cfg(feature = "std")]
impl crate::GeneratePkcs8 for SigningKey {
    /// Randomly generate a new PKCS#8 private key.
    fn generate_pkcs8() -> pkcs8::SecretDocument {
        use pkcs8::der::asn1::OctetStringRef;
        use zeroize::Zeroizing;

        let mut seed = Zeroizing::new([0u8; ed25519_dalek::SECRET_KEY_LENGTH]);
        getrandom::fill(&mut *seed).expect("OS randomness unavailable");
        let private_key = OctetStringRef::new(&*seed).expect("valid Ed25519 seed length");
        pkcs8::SecretDocument::encode_msg(&pkcs8::PrivateKeyInfoRef::new(
            super::ALGORITHM_ID,
            private_key,
        ))
        .expect("DER encoding error")
    }
}

impl Signer<Signature> for SigningKey {
    fn try_sign(&self, msg: &[u8]) -> signature::Result<Signature> {
        self.inner.try_sign(msg)
    }
}

impl TryFrom<&[u8]> for SigningKey {
    type Error = Error;

    fn try_from(bytes: &[u8]) -> Result<Self> {
        Self::from_bytes(bytes)
    }
}

impl fmt::Debug for SigningKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SigningKey")
            .field("verifying_key", &self.verifying_key())
            .finish()
    }
}

/// Ed25519 signer
pub trait Ed25519Signer: Signer<Signature> {
    /// Get the ECDSA verifying key for this signer
    fn verifying_key(&self) -> VerifyingKey;
}

impl<T> Ed25519Signer for T
where
    T: Signer<Signature>,
    VerifyingKey: for<'a> From<&'a T>,
{
    fn verifying_key(&self) -> VerifyingKey {
        self.into()
    }
}

#[cfg(test)]
mod tests {
    use super::SigningKey;
    use crate::{KeyRing, LoadPkcs8};

    #[test]
    fn load_v0_27_key() {
        // Signatory 0.27 stored the raw seed in the PKCS#8 privateKey field.
        let (_, doc) = pkcs8::SecretDocument::from_pem(concat!(
            "-----BEGIN PRIVATE KEY-----\n",
            "MCwCAQAwBQYDK2VwBCAqKioqKioqKioqKioqKioqKioqKioqKioqKioqKioqKg==\n",
            "-----END PRIVATE KEY-----\n",
        ))
        .unwrap();

        let mut ring = KeyRing::new();
        let handle = ring.load_pkcs8(doc.decode_msg().unwrap()).unwrap();
        let expected = SigningKey::from_bytes(&[42; 32]).unwrap();
        assert_eq!(handle.ed25519(), Some(expected.verifying_key()));
    }
}
