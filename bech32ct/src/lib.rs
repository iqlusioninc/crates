#![no_std]
#![forbid(unsafe_code)]
#![doc = include_str!("../README.md")]

mod alphabet;
mod bytes;
mod checksum;

use core::fmt;

/// Maximum length of the complete encoded string in either variant.
pub const MAX_LEN: usize = 90;

const CHECKSUM_LEN: usize = 6;
const MAX_HRP_LEN: usize = MAX_LEN - 1 - CHECKSUM_LEN;
const MAX_WORDS: usize = MAX_HRP_LEN - 1;

/// Checksum variant used by an encoding.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Variant {
    /// The original BIP 173 checksum.
    Bech32 = 1,
    /// The modified BIP 350 checksum.
    Bech32m = 0x2bc8_30a3,
}

/// Invalid input or insufficient output space.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Error;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("invalid Bech32 input or insufficient output space")
    }
}

impl core::error::Error for Error {}

#[derive(Default)]
struct Case {
    upper: u8,
    lower: u8,
}

impl Case {
    /// Record the original case and return the lowercase byte for polymod.
    fn fold(&mut self, byte: u8) -> u8 {
        let bit = letter_case_bit(byte);
        self.upper |= !byte & bit;
        self.lower |= byte & bit;
        byte | bit
    }

    fn mixed(&self) -> u8 {
        self.upper & self.lower
    }
}

// Only ASCII letters have a case bit. Wrapping subtraction moves a..z to
// 0..26. The high byte of the second subtraction masks the case bit.
fn letter_case_bit(byte: u8) -> u8 {
    let offset = (byte | 0x20).wrapping_sub(b'a');
    u16::from(offset).wrapping_sub(26).to_be_bytes()[0] & 0x20
}

/// Return 0xff outside the graphic ASCII range `!` through `~`, and zero inside it.
fn non_graphic_mask(byte: u8) -> u8 {
    let offset = byte.wrapping_sub(b'!');
    u16::from(b'~' - b'!')
        .wrapping_sub(u16::from(offset))
        .to_be_bytes()[0]
}

/// Encode a byte payload as lowercase ASCII, padding the last five-bit word with zeros.
///
/// # Errors
/// Returns [`Error`] for an invalid HRP, an encoding over [`MAX_LEN`], or a short output buffer.
pub fn encode<'o>(
    variant: Variant,
    hrp: &[u8],
    bytes: &[u8],
    out: &'o mut [u8],
) -> Result<&'o [u8], Error> {
    if bytes.len() > MAX_WORDS * 5 / 8 {
        return Err(Error);
    }
    let mut words = [0; MAX_WORDS];
    let words = &mut words[..(bytes.len() * 8).div_ceil(5)];
    bytes::to_words(bytes, words);
    encode_words(variant, hrp, words, out)
}

/// Encode raw five-bit words with no regrouping. The encoder emits lowercase ASCII.
///
/// An HRP may be uppercase or lowercase and may contain the separator character.
///
/// # Errors
/// Returns [`Error`] for an invalid HRP, a word above 31, an encoding over
/// [`MAX_LEN`], or a short output buffer.
pub fn encode_words<'o>(
    variant: Variant,
    hrp: &[u8],
    words: &[u8],
    out: &'o mut [u8],
) -> Result<&'o [u8], Error> {
    if !(1..=MAX_HRP_LEN).contains(&hrp.len()) || words.len() > MAX_HRP_LEN - hrp.len() {
        return Err(Error);
    }
    let len = hrp.len() + 1 + words.len() + CHECKSUM_LEN;
    let out = out.get_mut(..len).ok_or(Error)?;
    let (prefix, rest) = out.split_at_mut(hrp.len());
    let mut invalid = 0;
    let mut case = Case::default();
    let mut state = 1;
    for (&byte, dest) in hrp.iter().zip(prefix) {
        invalid |= non_graphic_mask(byte);
        *dest = case.fold(byte);
        state = checksum::step(state, *dest >> 5);
    }
    rest[0] = b'1';
    let (data, check) = rest[1..].split_at_mut(words.len());
    state = checksum::finish_hrp(state, hrp);
    for (&word, dest) in words.iter().zip(data) {
        invalid |= word >> 5;
        state = checksum::step(state, word & 31);
        *dest = alphabet::encode(word);
    }
    for _ in 0..CHECKSUM_LEN {
        state = checksum::step(state, 0);
    }
    state ^= variant as u32;
    for dest in check.iter_mut().rev() {
        *dest = alphabet::encode(state.to_le_bytes()[0]);
        state >>= 5;
    }

    if invalid | case.mixed() == 0 {
        Ok(out)
    } else {
        Err(Error)
    }
}

/// Verify the expected HRP and checksum and decode a canonically padded byte payload.
///
/// The returned variant identifies the checksum that was verified. Applications which
/// require a particular variant must check it.
///
/// # Errors
/// Returns [`Error`] for invalid input, a different HRP, noncanonical padding, or a short buffer.
pub fn decode<'o>(
    expected_hrp: &[u8],
    encoded: &[u8],
    out: &'o mut [u8],
) -> Result<(Variant, &'o [u8]), Error> {
    decode_inner(expected_hrp, encoded, out, Payload::Bytes)
}

/// Verify the expected HRP and checksum and decode raw five-bit words.
///
/// The expected HRP is compared case-insensitively. Its length fixes the public
/// separator position. The entire encoded string must use a single case.
///
/// # Errors
/// Returns [`Error`] for invalid input, a different HRP, or a short output buffer.
pub fn decode_words<'o>(
    expected_hrp: &[u8],
    encoded: &[u8],
    out: &'o mut [u8],
) -> Result<(Variant, &'o [u8]), Error> {
    decode_inner(expected_hrp, encoded, out, Payload::Words)
}

#[derive(Clone, Copy)]
enum Payload {
    Bytes,
    Words,
}

fn decode_inner<'o>(
    expected_hrp: &[u8],
    encoded: &[u8],
    out: &'o mut [u8],
    payload: Payload,
) -> Result<(Variant, &'o [u8]), Error> {
    if encoded.len() > MAX_LEN || !(1..=MAX_HRP_LEN).contains(&expected_hrp.len()) {
        return Err(Error);
    }
    let (hrp, rest) = encoded.split_at_checked(expected_hrp.len()).ok_or(Error)?;
    let (&separator, data) = rest.split_first().ok_or(Error)?;
    let word_count = data.len().checked_sub(CHECKSUM_LEN).ok_or(Error)?;
    let out_len = match payload {
        Payload::Bytes => word_count * 5 / 8,
        Payload::Words => word_count,
    };
    let out = out.get_mut(..out_len).ok_or(Error)?;

    let mut invalid = separator ^ b'1';
    let mut case = Case::default();
    let mut state = 1;
    for (&byte, &expected) in hrp.iter().zip(expected_hrp) {
        invalid |= non_graphic_mask(byte);
        let lower = case.fold(byte);
        invalid |= lower ^ (expected | letter_case_bit(expected));
        state = checksum::step(state, lower >> 5);
    }

    state = checksum::finish_hrp(state, hrp);
    let mut decoded = [0; MAX_WORDS + CHECKSUM_LEN];
    for (&byte, dest) in data.iter().zip(&mut decoded) {
        case.fold(byte);
        let word = alphabet::decode(byte);
        invalid |= word >> 5;
        *dest = word & 31;
        state = checksum::step(state, *dest);
    }
    invalid |= case.mixed();
    let words = &decoded[..word_count];
    match payload {
        Payload::Bytes => invalid |= bytes::from_words(words, out),
        Payload::Words => out.copy_from_slice(words),
    }

    // Bit 1 distinguishes the two valid residues. Select the candidate and
    // combine its *entire* difference with all syntax and padding errors.
    let modern = (state >> 1) & 1;
    let original = Variant::Bech32 as u32;
    let delta = original ^ Variant::Bech32m as u32;
    // The candidate bit is still secret on a checksum or syntax error.
    let expected = original ^ (delta & core::hint::black_box(modern).wrapping_neg());
    if (state ^ expected) | u32::from(invalid) != 0 {
        return Err(Error);
    }
    let variant = if modern == 0 {
        Variant::Bech32
    } else {
        Variant::Bech32m
    };
    Ok((variant, out))
}
