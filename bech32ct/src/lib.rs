#![no_std]
#![forbid(unsafe_code)]
#![doc = include_str!("../README.md")]

mod alphabet;
mod bytes;
mod checksum;

use core::fmt;

/// Maximum length accepted by the standard BIP 173 and BIP 350 functions.
pub const MAX_LEN: usize = 90;

const CHECKSUM_LEN: usize = 6;
const MAX_HRP_LEN: usize = MAX_LEN - 1 - CHECKSUM_LEN;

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

/// Encode a byte payload using the standard separator and 90-character limit.
///
/// See [`Codec::encode`] for padding and errors.
pub fn encode<'o>(
    variant: Variant,
    hrp: &[u8],
    bytes: &[u8],
    out: &'o mut [u8],
) -> Result<&'o [u8], Error> {
    Codec::STANDARD.encode(variant, hrp, bytes, out)
}

/// Encode five-bit words with the standard separator and 90-character limit.
///
/// See [`Codec::encode_words`] for input requirements.
pub fn encode_words<'o>(
    variant: Variant,
    hrp: &[u8],
    words: &[u8],
    out: &'o mut [u8],
) -> Result<&'o [u8], Error> {
    Codec::STANDARD.encode_words(variant, hrp, words, out)
}

/// Verify a standard string and return its checksum variant and byte payload.
///
/// See [`Codec::decode`] for padding and errors.
pub fn decode<'o>(
    expected_hrp: &[u8],
    encoded: &[u8],
    out: &'o mut [u8],
) -> Result<(Variant, &'o [u8]), Error> {
    Codec::STANDARD.decode(expected_hrp, encoded, out)
}

/// Verify a standard string and return its checksum variant and five-bit words.
///
/// See [`Codec::decode_words`] for input requirements.
pub fn decode_words<'o>(
    expected_hrp: &[u8],
    encoded: &[u8],
    out: &'o mut [u8],
) -> Result<(Variant, &'o [u8]), Error> {
    Codec::STANDARD.decode_words(expected_hrp, encoded, out)
}

#[derive(Clone, Copy)]
enum Payload {
    Bytes,
    Words,
}

/// Public framing parameters for a protocol using the Bech32 alphabet and checksum.
///
/// [BIP 173](https://bips.dev/173/) and [BIP 350](https://bips.dev/350/) specify
/// [`Codec::STANDARD`]. Other protocols can select their own separator and
/// length limit with [`Codec::new`] or omit length limits with [`Codec::unbounded`].
/// The separator is checked at the expected position but is outside the checksum.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Codec {
    separator: u8,
    max_len: Option<usize>,
}

impl Codec {
    /// Standard framing, also used by the free functions.
    pub const STANDARD: Self = Self {
        separator: b'1',
        max_len: Some(MAX_LEN),
    };

    /// Set a separator and an inclusive limit on the complete encoded length.
    ///
    /// Accepts `1` or ASCII punctuation. Neither can occur in the data alphabet.
    /// The human-readable part (HRP) remains 1 to 83 characters.
    /// The shortest string contains one HRP byte, a separator, and six check symbols.
    /// Protocols exceeding 90 characters cannot assume the BIPs' error detection
    /// guarantees for their longer strings.
    pub const fn new(separator: u8, max_len: usize) -> Option<Self> {
        if Self::unbounded(separator).is_some() && max_len >= 2 + CHECKSUM_LEN {
            Some(Self {
                separator,
                max_len: Some(max_len),
            })
        } else {
            None
        }
    }

    /// Set a separator without imposing a maximum HRP or encoded length.
    ///
    /// Accepts `1` or ASCII punctuation. The HRP must still be nonempty graphic
    /// ASCII. Both the input and output must fit in the supplied slices.
    /// Processing takes linear time and constant scratch space. Applications
    /// should check their resource budgets before allocating output buffers.
    /// The BIPs' error detection guarantees need not hold for longer strings.
    pub const fn unbounded(separator: u8) -> Option<Self> {
        if separator == b'1' || separator.is_ascii_punctuation() {
            Some(Self {
                separator,
                max_len: None,
            })
        } else {
            None
        }
    }

    /// Exact buffer length for [`Self::encode`], including the HRP, separator,
    /// and checksum. Returns `None` if the lengths violate the framing rules
    /// or the result cannot be represented by a Rust byte slice.
    pub fn encoded_len(self, hrp_len: usize, byte_len: usize) -> Option<usize> {
        // Five bytes occupy eight words. Splitting off whole groups avoids
        // overflowing the bit count 8 * byte_len when the output still fits.
        // Round up only the last group to include the zero padding.
        let words = (byte_len / 5)
            .checked_mul(8)?
            .checked_add((byte_len % 5 * 8).div_ceil(5))?;
        self.encoded_word_len(hrp_len, words)
    }

    fn encoded_word_len(self, hrp_len: usize, words: usize) -> Option<usize> {
        let len = hrp_len.checked_add(1 + CHECKSUM_LEN)?.checked_add(words)?;
        self.accepts_lengths(hrp_len, len).then_some(len)
    }

    fn accepts_lengths(self, hrp_len: usize, len: usize) -> bool {
        hrp_len != 0
            && len <= isize::MAX as usize
            && self
                .max_len
                .is_none_or(|limit| hrp_len <= MAX_HRP_LEN && len <= limit)
    }

    /// Encode bytes as lowercase ASCII. Pad the last five-bit word with zero bits.
    ///
    /// # Errors
    /// Returns [`Error`] for an invalid HRP, an overlong encoding, or a short buffer.
    pub fn encode<'o>(
        self,
        variant: Variant,
        hrp: &[u8],
        bytes: &[u8],
        out: &'o mut [u8],
    ) -> Result<&'o [u8], Error> {
        self.encode_inner(variant, hrp, bytes, out, Payload::Bytes)
    }

    /// Encode raw five-bit words as lowercase ASCII without regrouping.
    ///
    /// An HRP may be uppercase or lowercase and may contain the separator.
    ///
    /// # Errors
    /// Returns [`Error`] for an invalid HRP, a word above 31, an overlong
    /// encoding, or a short buffer.
    pub fn encode_words<'o>(
        self,
        variant: Variant,
        hrp: &[u8],
        words: &[u8],
        out: &'o mut [u8],
    ) -> Result<&'o [u8], Error> {
        self.encode_inner(variant, hrp, words, out, Payload::Words)
    }

    fn encode_inner<'o>(
        self,
        variant: Variant,
        hrp: &[u8],
        input: &[u8],
        out: &'o mut [u8],
        payload: Payload,
    ) -> Result<&'o [u8], Error> {
        let len = match payload {
            Payload::Bytes => self.encoded_len(hrp.len(), input.len()),
            Payload::Words => self.encoded_word_len(hrp.len(), input.len()),
        }
        .ok_or(Error)?;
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
        rest[0] = self.separator;
        state = checksum::finish_hrp(state, hrp);

        // Use the caller's output for the words, then replace each word with
        // its character as it enters polymod. No scratch array grows with the limit.
        let (data, check) = rest[1..]
            .split_last_chunk_mut::<CHECKSUM_LEN>()
            .ok_or(Error)?;
        match payload {
            Payload::Bytes => bytes::to_words(input, data),
            Payload::Words => data.copy_from_slice(input),
        }
        for dest in data {
            let word = *dest;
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
    /// Applications requiring a specific variant can use [`Self::decode_variant`].
    ///
    /// # Errors
    /// Returns [`Error`] for invalid input, a different HRP, noncanonical padding,
    /// an overlong encoding, or a short buffer.
    pub fn decode<'o>(
        self,
        expected_hrp: &[u8],
        encoded: &[u8],
        out: &'o mut [u8],
    ) -> Result<(Variant, &'o [u8]), Error> {
        self.decode_inner(None, expected_hrp, encoded, out, Payload::Bytes)
    }

    /// Verify the required checksum variant and HRP and decode a byte payload.
    ///
    /// The caller chooses the variant publicly. The decoder checks its residue
    /// together with the syntax and padding, revealing only success or failure.
    ///
    /// # Errors
    /// Returns [`Error`] for a different checksum variant or any condition
    /// rejected by [`Self::decode`].
    pub fn decode_variant<'o>(
        self,
        variant: Variant,
        expected_hrp: &[u8],
        encoded: &[u8],
        out: &'o mut [u8],
    ) -> Result<&'o [u8], Error> {
        self.decode_inner(Some(variant), expected_hrp, encoded, out, Payload::Bytes)
            .map(|(_, bytes)| bytes)
    }

    /// Verify the expected HRP and checksum and decode raw five-bit words.
    ///
    /// The expected HRP is compared case-insensitively. Its length fixes the
    /// public separator position. The entire string must use a single case.
    ///
    /// # Errors
    /// Returns [`Error`] for invalid input, a different HRP, an overlong encoding,
    /// or a short buffer.
    pub fn decode_words<'o>(
        self,
        expected_hrp: &[u8],
        encoded: &[u8],
        out: &'o mut [u8],
    ) -> Result<(Variant, &'o [u8]), Error> {
        self.decode_inner(None, expected_hrp, encoded, out, Payload::Words)
    }

    fn decode_inner<'o>(
        self,
        required: Option<Variant>,
        expected_hrp: &[u8],
        encoded: &[u8],
        out: &'o mut [u8],
        payload: Payload,
    ) -> Result<(Variant, &'o [u8]), Error> {
        if !self.accepts_lengths(expected_hrp.len(), encoded.len()) {
            return Err(Error);
        }
        let (hrp, rest) = encoded.split_at_checked(expected_hrp.len()).ok_or(Error)?;
        let (&separator, data) = rest.split_first().ok_or(Error)?;
        let word_count = data.len().checked_sub(CHECKSUM_LEN).ok_or(Error)?;
        let out_len = match payload {
            // Eight words give five whole bytes. Counting the tail separately
            // computes floor(5 * word_count / 8) without overflowing.
            Payload::Bytes => word_count / 8 * 5 + word_count % 8 * 5 / 8,
            Payload::Words => word_count,
        };
        let out = out.get_mut(..out_len).ok_or(Error)?;

        let mut invalid = separator ^ self.separator;
        let mut case = Case::default();
        let mut state = 1;
        for (&byte, &expected) in hrp.iter().zip(expected_hrp) {
            invalid |= non_graphic_mask(byte);
            let lower = case.fold(byte);
            invalid |= lower ^ (expected | letter_case_bit(expected));
            state = checksum::step(state, lower >> 5);
        }

        // Feed every symbol to polymod, including the six check symbols.
        // Only the preceding words contribute bits to the decoded payload.
        state = checksum::finish_hrp(state, hrp);
        let (data, check) = data.split_at(word_count);
        let mut decode_word = |&byte: &u8| {
            case.fold(byte);
            let word = alphabet::decode(byte);
            invalid |= word >> 5;
            state = checksum::step(state, word & 31);
            word & 31
        };
        let body = data.iter().map(&mut decode_word);
        let padding = match payload {
            Payload::Bytes => bytes::from_words(body, out),
            Payload::Words => {
                for (dest, word) in out.iter_mut().zip(body) {
                    *dest = word;
                }
                0
            }
        };
        for byte in check {
            decode_word(byte);
        }
        invalid |= case.mixed() | padding;

        // With a public checksum choice, fold its residue into the same
        // decision as every other error. The other variant is never tested.
        if let Some(variant) = required {
            if (state ^ variant as u32) | u32::from(invalid) != 0 {
                return Err(Error);
            }
            return Ok((variant, out));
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
}
