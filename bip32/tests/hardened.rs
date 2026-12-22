//! Fully hardened paths from the [BIP32 test vectors]. Expected scalars
//! are the final 32 bytes of each decoded extended private key.
//!
//! [BIP32 test vectors]: https://github.com/bitcoin/bips/blob/master/bip-0032.mediawiki#test-vectors

#![cfg(feature = "hardened")]

use bip32::{ChildNumber, Error, HardenedKey, Result};
use hex_literal::hex;

#[test]
fn vector_1() -> Result<()> {
    let seed = hex!("000102030405060708090a0b0c0d0e0f");
    assert_eq!(
        HardenedKey::derive_from_path(&seed, &[])?.as_bytes(),
        &hex!("e8f32e723decf4051aefac8e2c93c9c5b214313817cdb01a1494b917c8436b35")
    );
    assert_eq!(
        HardenedKey::derive_from_path(&seed, &[0])?.as_bytes(),
        &hex!("edb2e14f9ee77d26dd93b4ecede8d16ed408ce149b6cd80b0715a2d911a0afea")
    );
    Ok(())
}

#[test]
fn vector_4_preserves_leading_zeros() -> Result<()> {
    // The zero at the start of m/0' must also be in the HMAC for m/0'/1'.
    let seed = hex!("3ddd5602285899a946114506157c7997e5444528f3003f6134712147db19b678");
    assert_eq!(
        HardenedKey::derive_from_path(&seed, &[0])?.as_bytes(),
        &hex!("00d948e9261e41362a688b916f297121ba6bfb2274a3575ac0e456551dfd7f7e")
    );
    assert_eq!(
        HardenedKey::derive_from_path(&seed, &[0, 1])?.as_bytes(),
        &hex!("3a2086edd7d9df86c3487a5905a1712a9aa664bce8cc268141e07549eaa8661d")
    );
    Ok(())
}

#[test]
fn path_limits() -> Result<()> {
    let seed = [42; 64];
    let high_bit = ChildNumber::HARDENED_FLAG;
    HardenedKey::derive_from_path(&seed, &[high_bit - 1; 255])?;
    assert_eq!(
        HardenedKey::derive_from_path(&seed, &[0; 256]).unwrap_err(),
        Error::Depth
    );
    assert_eq!(
        HardenedKey::derive_from_path(&seed, &[0, high_bit]).unwrap_err(),
        Error::ChildNumber
    );
    assert_eq!(
        HardenedKey::derive_from_path(&seed[..15], &[]).unwrap_err(),
        Error::SeedLength
    );
    Ok(())
}

#[test]
fn redacts_private_key() -> Result<()> {
    let key = HardenedKey::derive_from_path(&[42; 64], &[0])?;
    assert_eq!(format!("{key:?}"), "HardenedKey { .. }");
    Ok(())
}

#[cfg(feature = "secp256k1")]
#[test]
fn matches_xprv_at_each_level() -> Result<()> {
    let seed = [42; 64];
    let path = [83_696_968, 505_153, 133, 201, 1, 0x7fff_ffff];
    let mut parent = bip32::XPrv::new(&seed)?;
    for (i, &index) in path.iter().enumerate() {
        parent = parent.derive_child(ChildNumber::new(index, true)?)?;
        let key = HardenedKey::derive_from_path(&seed, &path[..=i])?;
        assert_eq!(key.as_bytes(), &parent.to_bytes());
    }
    Ok(())
}
