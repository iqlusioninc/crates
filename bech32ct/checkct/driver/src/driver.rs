use crate::rng::{PrivateRng, PublicRng};
use bech32ct::{Variant, decode, decode_words, encode, encode_words};
use checkct_macros::checkct;
use core::hint::black_box;

const KEY_BYTES: usize = 32;
const KEY_WORDS: usize = (8 * KEY_BYTES).div_ceil(5);
const KEY_WIRE: usize = 2 + 1 + KEY_WORDS + 6;

fn secret<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    PrivateRng.fill_bytes(&mut bytes);
    bytes
}

fn public_bit() -> bool {
    PublicRng.next_u32() & 1 != 0
}

fn variant() -> Variant {
    if public_bit() {
        Variant::Bech32m
    } else {
        Variant::Bech32
    }
}

fn valid_hrp() -> [u8; 2] {
    let case = secret::<1>()[0] & 0x20;
    secret().map(|b| (b'A' + (b & 15)) | case)
}

#[checkct]
pub fn encode_bytes_valid() {
    let bytes = secret::<KEY_BYTES>();
    let len = if public_bit() { 2 } else { KEY_BYTES };
    let mut out = [0; KEY_WIRE];
    let _ = black_box(encode(variant(), &valid_hrp(), &bytes[..len], &mut out));
    black_box(out);
}

#[checkct]
pub fn encode_words_valid() {
    let words = secret::<KEY_WORDS>().map(|b| b & 31);
    let len = if public_bit() { 4 } else { KEY_WORDS };
    let mut out = [0; KEY_WIRE];
    let _ = black_box(encode_words(
        variant(),
        &valid_hrp(),
        &words[..len],
        &mut out,
    ));
    black_box(out);
}

#[checkct]
pub fn encode_bytes_invalid() {
    let mut hrp = secret::<2>();
    // At least one HRP byte is non-ASCII. Its position is secret.
    hrp[1] |= !hrp[0] & 0x80;
    let mut out = [0; 13];
    let _ = black_box(encode(variant(), &hrp, &secret::<2>(), &mut out));
    black_box(out);
}

#[checkct]
pub fn encode_words_invalid() {
    let mut words = secret::<4>();
    // At least one word is outside the five-bit range.
    words[3] |= !words[0] & 32;
    let mut out = [0; 13];
    let _ = black_box(encode_words(variant(), &secret::<2>(), &words, &mut out));
    black_box(out);
}

fn malformed(buf: &mut [u8; KEY_WIRE]) -> &[u8] {
    let len = if public_bit() { 13 } else { KEY_WIRE };
    let wire = &mut buf[..len];
    PrivateRng.fill_bytes(wire);
    // Either the separator or the last checksum character is non-ASCII.
    wire[len - 1] |= !wire[2] & 0x80;
    wire
}

#[checkct]
pub fn decode_bytes_invalid() {
    let mut out = [0; KEY_BYTES];
    let _ = black_box(decode(
        &secret::<2>(),
        malformed(&mut [0; KEY_WIRE]),
        &mut out,
    ));
    black_box(out);
}

#[checkct]
pub fn decode_words_invalid() {
    let mut out = [0; KEY_WORDS];
    let _ = black_box(decode_words(
        &secret::<2>(),
        malformed(&mut [0; KEY_WIRE]),
        &mut out,
    ));
    black_box(out);
}

// Each valid wire contains only lowercase letters and digits, including the HRP
// and separator. Bit 6 identifies the letters whose case bit can be flipped.
fn vary_case(wire: &mut [u8]) {
    let case = secret::<1>()[0] & 0x20;
    for byte in wire {
        *byte ^= (*byte >> 1) & case;
    }
}

#[checkct]
pub fn decode_bytes_valid() {
    // The last octet and wire case are secret. Run each public length directly
    // so the solver can address the input buffer concretely on every target.
    for len in [1, KEY_BYTES] {
        let mut bytes = [0; KEY_BYTES];
        bytes[len - 1] = secret::<1>()[0];
        let mut wire = [0; KEY_WIRE];
        let n = encode(variant(), b"hr", &bytes[..len], &mut wire)
            .unwrap()
            .len();
        vary_case(&mut wire[..n]);
        let mut out = [0; KEY_BYTES];
        let _ = black_box(decode(b"hr", &wire[..n], &mut out));
        black_box(out);
    }
}

#[checkct]
pub fn decode_words_valid() {
    let word = secret::<1>().map(|b| b & 31);
    let mut wire = [0; 10];
    encode_words(variant(), b"hr", &word, &mut wire).unwrap();
    vary_case(&mut wire);
    let mut out = [0; 1];
    let _ = black_box(decode_words(b"hr", &wire, &mut out));
    black_box(out);
}

// BIP 173's "a12uel5l" with the last checksum symbol replaced by 'r' or 's'.
// Both return Err. Their polymod residues differ in the candidate variant bit.
#[checkct]
pub fn decode_checksum_error() {
    let mut wire = *b"a12uel5l";
    wire[7] = b'r' + (secret::<1>()[0] & 1);
    let _ = black_box(decode_words(b"a", &wire, &mut []));
}

// An invalid separator fixes the outcome while the first symbol ranges over
// every byte, including controls and non-ASCII aliases of alphabet characters.
#[checkct]
pub fn decode_symbol_on_error() {
    let mut wire = *b"a!2uel5l";
    wire[2] = secret::<1>()[0];
    let _ = black_box(decode_words(b"a", &wire, &mut []));
}
