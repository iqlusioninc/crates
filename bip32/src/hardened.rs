//! Fully hardened [BIP32] private derivation.
//!
//! The master key and each child are a scalar k and a chain code c. For a
//! hardened child, CKDpriv uses c as the HMAC key and k in the message.
//! Following the entire path requires only HMAC-SHA512 and integer addition
//! modulo the group order.
//!
//! [BIP32]: https://github.com/bitcoin/bips/blob/master/bip-0032.mediawiki#specification-key-derivation

use crate::{ChildNumber, Depth, Error, PrivateKeyBytes, Result, private_key::Derivation};
use core::fmt;
use crypto_bigint::{CtLt, NonZero, U256};
use zeroize::{ZeroizeOnDrop, Zeroizing};

/// Order n of the secp256k1 generator G from [SEC 2, section 2.4.1].
///
/// [SEC 2, section 2.4.1]: https://www.secg.org/sec2-v2.pdf
const ORDER: NonZero<U256> = NonZero::<U256>::from_be_hex(
    "FFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFEBAAEDCE6AF48A03BBFD25E8CD0364141",
);

/// A [BIP32] private key derived along a fully hardened path.
///
/// Hardened derivation uses the parent private key directly. This lets
/// us skip public keys and fingerprints while retaining BIP32's scalar
/// addition modulo the secp256k1 group order.
///
/// The final 32-byte scalar is zeroized on drop. The caller owns the seed.
/// Keep both secret. For [BIP85], use the scalar as the message to
/// HMAC-SHA512 keyed by `bip-entropy-from-k`.
///
/// [BIP32]: https://github.com/bitcoin/bips/blob/master/bip-0032.mediawiki#child-key-derivation-ckd-functions
/// [BIP85]: https://github.com/bitcoin/bips/blob/master/bip-0085.mediawiki#specification
pub struct HardenedKey(Zeroizing<PrivateKeyBytes>);

impl HardenedKey {
    /// Derive a private key from a 16-, 32-, or 64-byte seed.
    ///
    /// Supply indices below 2^31 with the hardened bit clear. Each index
    /// is hardened exactly once. An empty path selects the master key.
    ///
    /// ```
    /// use bip32::HardenedKey;
    /// use hmac::{Hmac, KeyInit, Mac};
    /// use sha2::Sha512;
    /// # let seed = [0u8; 64];
    ///
    /// // BIP85 path m/83696968'/0'/0'
    /// let key = HardenedKey::derive_from_path(&seed, &[83_696_968, 0, 0])?;
    /// let mut mac = Hmac::<Sha512>::new_from_slice(b"bip-entropy-from-k")?;
    /// mac.update(key.as_bytes());
    /// let entropy = mac.finalize();
    /// # assert_eq!(entropy.as_bytes().len(), 64);
    /// # Ok::<(), bip32::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns [`Error::SeedLength`] for an unsupported seed length,
    /// [`Error::Depth`] for more than 255 indices, and [`Error::ChildNumber`]
    /// for an out-of-range index. An invalid master key, tweak, or child
    /// key returns [`Error::Crypto`] without trying the next index.
    pub fn derive_from_path(seed: &[u8], path: &[u32]) -> Result<Self> {
        // Match the one-byte depth limit of extended keys.
        if path.len() > usize::from(Depth::MAX) {
            return Err(Error::Depth);
        }

        // At the root, I_L is the private key itself. Keep I_R in the
        // HMAC output so the chain code never needs a separate copy.
        let mut output = Derivation::master(seed)?;
        let (master, _) = output.split();
        let mut key = Self::from_master(master)?;

        for &index in path {
            // For index j, CKDpriv uses i = j + 2^31. Reject a pre-set
            // high bit so two inputs cannot select the same child.
            let i = ChildNumber::new(index, true)?;
            let (_, chain_code) = output.split();
            output = Derivation::hardened(key.as_bytes(), chain_code, i)?;

            // At every subsequent level, I_L is an offset from the parent.
            let (tweak, _) = output.split();
            key.add_tweak(tweak)?;
        }

        Ok(key)
    }

    /// Borrow the big-endian private key, including any leading zeros.
    pub fn as_bytes(&self) -> &PrivateKeyBytes {
        &self.0
    }

    /// BIP32 master key generation requires 0 < k < n.
    fn from_master(bytes: &PrivateKeyBytes) -> Result<Self> {
        let k = Zeroizing::new(U256::from_be_slice(bytes));
        if !(k.is_nonzero() & k.ct_lt(&ORDER)).to_bool() {
            return Err(Error::Crypto);
        }

        Ok(Self(Zeroizing::new(*bytes)))
    }

    /// Apply the private child key equation from BIP32 CKDpriv.
    fn add_tweak(&mut self, bytes: &PrivateKeyBytes) -> Result<()> {
        // The tweak t = parse256(I_L) may be zero. In that case the
        // scalar stays the same and derivation continues with the new I_R.
        let tweak = Zeroizing::new(U256::from_be_slice(bytes));
        if !tweak.ct_lt(&ORDER).to_bool() {
            return Err(Error::Crypto);
        }

        // Both operands are below n, so their sum is below 2n as required
        // by add_mod. The child k' = (k + t) mod n must be nonzero.
        let parent = Zeroizing::new(U256::from_be_slice(self.as_bytes()));
        let child = Zeroizing::new(parent.add_mod(&tweak, &ORDER));
        if child.is_zero().to_bool() {
            return Err(Error::Crypto);
        }

        // The next HMAC uses ser256(k'), always exactly 32 bytes.
        let encoded = Zeroizing::new(child.to_be_bytes());
        self.0.copy_from_slice(encoded.as_slice());
        Ok(())
    }
}

impl fmt::Debug for HardenedKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HardenedKey").finish_non_exhaustive()
    }
}

impl ZeroizeOnDrop for HardenedKey {}

#[cfg(test)]
mod tests {
    use super::{Error, HardenedKey, ORDER, Result, U256};

    #[test]
    fn scalar_boundaries() -> Result<()> {
        // Inject I_L directly. Finding these cases via HMAC is infeasible.
        let zero = [0u8; 32];
        let one = U256::ONE.to_be_bytes().into();
        let n = ORDER.to_be_bytes().into();
        let n_minus_one = ORDER.wrapping_sub(&U256::ONE).to_be_bytes().into();

        // Zero is invalid for a master key but valid as an additive tweak.
        assert!(matches!(
            HardenedKey::from_master(&zero),
            Err(Error::Crypto)
        ));
        assert!(matches!(HardenedKey::from_master(&n), Err(Error::Crypto)));
        let mut key = HardenedKey::from_master(&one)?;
        key.add_tweak(&zero)?;
        assert_eq!(key.as_bytes(), &one);

        // Reject t >= n before reduction and reject a zero child afterwards.
        assert_eq!(key.add_tweak(&n), Err(Error::Crypto));
        assert_eq!(key.add_tweak(&n_minus_one), Err(Error::Crypto));

        // Adding the two largest valid operands needs a 257th carry bit.
        // (n - 1) + (n - 1) = 2n - 2, which reduces to n - 2.
        let mut key = HardenedKey::from_master(&n_minus_one)?;
        key.add_tweak(&n_minus_one)?;
        let expected = ORDER.wrapping_sub(&U256::from(2u8));
        assert_eq!(key.as_bytes(), expected.to_be_bytes().as_slice());
        Ok(())
    }
}
