//! Convert between octets and Bech32's five-bit words, most significant bit first.

/// Write exactly `ceil(8 * bytes.len() / 5)` words, padding the last with zero bits.
#[allow(clippy::cast_possible_truncation)] // Only the low five bits are extracted.
pub(crate) fn to_words(bytes: &[u8], words: &mut [u8]) {
    let mut input = bytes.iter().copied();
    let mut window = 0u16;
    let mut bits = 0;

    for word in words {
        if bits < 5 {
            // A virtual zero octet supplies the padding in the final word.
            window = (window << 8) | u16::from(input.next().unwrap_or(0));
            bits += 8;
        }
        bits -= 5;
        *word = ((window >> bits) & 31) as u8;
    }
}

/// Write exactly `floor(5 * words.len() / 8)` bytes from words in `0..32`.
/// Return zero for canonical padding and a nonzero value for any padding error.
#[allow(clippy::cast_possible_truncation)] // Higher bits have already been emitted.
pub(crate) fn from_words(words: impl Iterator<Item = u8>, bytes: &mut [u8]) -> u8 {
    let mut window = 0u16;
    let mut bits = 0;
    let mut written = 0;

    for word in words {
        window = (window << 5) | u16::from(word);
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            bytes[written] = (window >> bits) as u8;
            written += 1;
        }
    }

    // Canonical padding occupies at most four bits, all zero.
    let padding = (window as u8) & ((1u8 << bits) - 1);
    padding | u8::from(bits >= 5)
}
