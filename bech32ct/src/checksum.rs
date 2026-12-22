//! The 30-bit polymod shared by Bech32 and Bech32m.

const GENERATORS: [u32; 5] = [0x3b6a57b2, 0x26508e6d, 0x1ea119fa, 0x3d4233dd, 0x2a1462b3];

/// Append one five-bit word. Each outgoing bit masks a generator polynomial.
#[inline]
pub(crate) fn step(state: u32, word: u8) -> u32 {
    let mut top = state >> 25;
    let mut next = ((state & 0x01ff_ffff) << 5) ^ u32::from(word);
    // Hide the one-bit range from LLVM so it keeps the five masks as arithmetic.
    let one = core::hint::black_box(1u32);
    for generator in GENERATORS {
        next ^= generator & (top & one).wrapping_neg();
        top >>= 1;
    }
    next
}

/// After the high bits, append a zero and each HRP byte's case-independent low bits.
pub(crate) fn finish_hrp(high_bits: u32, hrp: &[u8]) -> u32 {
    let mut state = step(high_bits, 0);
    for &byte in hrp {
        state = step(state, byte & 31);
    }
    state
}
