//! Bech32's alphabet as a fixed network of bitwise selects.

const ALPHABET: &[u8; 32] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";
const INVALID: u8 = 0x80;

// Each constant holds eight characters in little-endian byte lanes.
const ENCODE: [u64; 4] = {
    let mut groups = [0; 4];
    let mut i = 0;
    while i < ALPHABET.len() {
        groups[i / 8] |= (ALPHABET[i] as u64) << (8 * (i % 8));
        i += 1;
    }
    groups
};

// ASCII's bit 6 distinguishes letters from digits and bit 5 changes case.
// The low five bits distinguish characters within each class.
const fn slot(byte: u8) -> u8 {
    (byte & 31) | ((byte >> 1) & 32)
}

const DECODE: [u64; 8] = {
    let mut groups = [u64::from_le_bytes([INVALID; 8]); 8];
    let mut i = 0;
    while i < ALPHABET.len() {
        let index = slot(ALPHABET[i]) as usize;
        let shift = 8 * (index % 8);
        let group = &mut groups[index / 8];
        *group = (*group & !(0xff << shift)) | ((i as u64) << shift);
        i += 1;
    }
    groups
};

/// Select between packed constants with a single bit of the input.
#[inline(always)]
fn select(a: u64, b: u64, index: u8, bit: u32) -> u64 {
    let mask = 0u64.wrapping_sub(u64::from((index >> bit) & 1));
    a ^ ((a ^ b) & mask)
}

/// Select a group of eight according to bits 3 and 4.
#[inline(always)]
fn group(a: u64, b: u64, c: u64, d: u64, index: u8) -> u64 {
    select(select(a, b, index, 3), select(c, d, index, 3), index, 4)
}

/// Fold eight byte lanes down to one, using only fixed shifts.
#[inline(always)]
fn lane(group: u64, index: u8) -> u8 {
    let four = select(group, group >> 32, index, 2);
    let two = select(four, four >> 16, index, 1);
    select(two, two >> 8, index, 0).to_le_bytes()[0]
}

/// Encode the low five bits of a word to a lowercase ASCII character.
// Share the lookup across the six checksum symbols on AArch64. Inlining it
// autovectorizes these calls into an FMOV that BINSEC 0.11.3 cannot lift.
#[cfg_attr(target_arch = "aarch64", inline(never))]
pub(crate) fn encode(word: u8) -> u8 {
    let [a, b, c, d] = ENCODE;
    lane(group(a, b, c, d, word), word)
}

/// Decode either letter case, returning 0x80 for invalid bytes.
pub(crate) fn decode(byte: u8) -> u8 {
    // Non-graphic bytes can alias valid slots after removing case. Map them to slot zero.
    let index = slot(byte) & !crate::non_graphic_mask(byte);
    let [a, b, c, d, e, f, g, h] = DECODE;
    let digits = group(a, b, c, d, index);
    let letters = group(e, f, g, h, index);
    lane(select(digits, letters, index, 5), index)
}

#[cfg(test)]
mod tests {
    use super::{ALPHABET, INVALID, decode, encode};

    #[test]
    fn all_byte_values() {
        for byte in u8::MIN..=u8::MAX {
            assert_eq!(encode(byte), ALPHABET[usize::from(byte & 31)]);
            let expected = (0u8..)
                .zip(ALPHABET)
                .find(|(_, c)| c.eq_ignore_ascii_case(&byte))
                .map_or(INVALID, |(word, _)| word);
            assert_eq!(decode(byte), expected, "input 0x{byte:02x}");
        }
    }
}
