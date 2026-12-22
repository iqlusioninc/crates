//! Generic checksum vectors from BIP 173 and BIP 350. See LICENSE-BIP for their license.

use bech32ct::{Codec, Variant, decode, decode_words, encode, encode_words};

const BECH32: &[&[u8]] = &[
    b"A12UEL5L",
    b"a12uel5l",
    b"an83characterlonghumanreadablepartthatcontainsthenumber1andtheexcludedcharactersbio1tt5tgs",
    b"abcdef1qpzry9x8gf2tvdw0s3jn54khce6mua7lmqqqxw",
    b"11qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqc8247j",
    b"split1checkupstagehandshakeupstreamerranterredcaperred2y9e3w",
    b"?1ezyfcl",
];

const BECH32M: &[&[u8]] = &[
    b"A1LQFN3A",
    b"a1lqfn3a",
    b"an83characterlonghumanreadablepartthatcontainsthetheexcludedcharactersbioandnumber11sg7hg6",
    b"abcdef1l7aum6echk45nj3s0wdvt2fg8x9yrzpqzd3ryx",
    b"11llllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllludsr8",
    b"split1checkupstagehandshakeupstreamerranterredcaperredlc445v",
    b"?1v759aa",
];

const INVALID: &[&[u8]] = &[
    // BIP 173
    b"\x201nwldj5",
    b"\x7f1axkwrx",
    b"\x801eym55h",
    b"an84characterslonghumanreadablepartthatcontainsthenumber1andtheexcludedcharactersbio1569pvx",
    b"pzry9x0s0muk",
    b"1pzry9x0s0muk",
    b"x1b4n0q5v",
    b"li1dgmt3",
    b"de1lg7wt\xff",
    b"A1G7SGD8",
    b"10a06t8",
    b"1qzzfhee",
    // BIP 350
    b"\x201xj0phk",
    b"\x7f1g6xzxy",
    b"\x801vctc34",
    b"an84characterslonghumanreadablepartthatcontainsthetheexcludedcharactersbioandnumber11d6pts4",
    b"qyrz8wqd2c9m",
    b"1qyrz8wqd2c9m",
    b"y1b0jsk6g",
    b"lt1igcx5c0",
    b"in1muywd",
    b"mm1crxm3i",
    b"au1s5cgom",
    b"M1VUXWEZ",
    b"16plkw9",
    b"1p2gdwpf",
];

const ALPHABET: &[u8; 32] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";
const VARIANTS: [Variant; 2] = [Variant::Bech32, Variant::Bech32m];

#[test]
fn generic_bip_vectors() {
    for (variant, examples) in [(Variant::Bech32, BECH32), (Variant::Bech32m, BECH32M)] {
        for &example in examples {
            let split = example.iter().rposition(|&b| b == b'1').expect("separator");
            let hrp = &example[..split];
            let words: Vec<u8> = example[split + 1..example.len() - 6]
                .iter()
                .map(|ch| {
                    let i = ALPHABET.iter().position(|b| *b == ch.to_ascii_lowercase());
                    u8::try_from(i.expect("character in alphabet")).expect("five bits")
                })
                .collect();

            let mut buf = [0; 90];
            assert_eq!(
                encode_words(variant, hrp, &words, &mut buf).expect("encode"),
                example.to_ascii_lowercase()
            );
            for wire in [example.to_ascii_uppercase(), example.to_ascii_lowercase()] {
                assert_eq!(
                    decode_words(hrp, &wire, &mut buf).expect("decode"),
                    (variant, words.as_slice())
                );
            }
        }
    }
}

#[test]
fn invalid_bip_vectors() {
    for &wire in INVALID {
        let split = wire.iter().rposition(|&b| b == b'1').unwrap_or(1);
        let hrp = &wire[..split];
        assert!(decode_words(hrp, wire, &mut [0; 90]).is_err(), "{wire:?}");
    }
}

#[test]
fn symbol_decoder_accepts_only_the_matching_alphabet_byte() {
    for variant in VARIANTS {
        for (word, letter) in (0u8..32).zip(ALPHABET) {
            let mut buf = [0; 90];
            let mut wire = encode_words(variant, b"a", &[word], &mut buf)
                .expect("encode one symbol")
                .to_vec();
            for byte in 0..=u8::MAX {
                wire[2] = byte;
                let mut dst = [0];
                let decoded = decode_words(b"a", &wire, &mut dst);
                if byte == *letter {
                    assert_eq!(decoded.expect("canonical byte"), (variant, &[word][..]));
                } else {
                    // Uppercase letters also fail: the wire HRP is lowercase.
                    assert!(decoded.is_err(), "byte {byte:#04x} decoded as {word}");
                }
            }
        }
        for invalid_word in 32..=u8::MAX {
            assert!(encode_words(variant, b"a", &[invalid_word], &mut [0; 90]).is_err());
        }
    }
}

#[test]
fn hrp_case_folding_preserves_every_printable_nonletter() {
    for byte in 0..=u8::MAX {
        let mut buf = [0; 10];
        let hrp = [byte];
        let wire = encode_words(Variant::Bech32m, &hrp, &[], &mut buf);
        if byte.is_ascii_graphic() {
            let wire = wire.expect("printable HRP");
            assert_eq!(wire[0], byte.to_ascii_lowercase());
            assert_eq!(
                decode_words(&hrp, wire, &mut []),
                Ok((Variant::Bech32m, &[][..]))
            );
        } else {
            assert!(wire.is_err());
        }
        for first in *b"aA" {
            let mixed = (first.is_ascii_uppercase() && byte.is_ascii_lowercase())
                || (first.is_ascii_lowercase() && byte.is_ascii_uppercase());
            assert_eq!(
                encode_words(Variant::Bech32, &[first, byte], &[], &mut buf).is_ok(),
                byte.is_ascii_graphic() && !mixed,
            );
        }
    }
}

#[test]
fn hrp_and_buffer_boundaries() {
    for variant in VARIANTS {
        let mut buf = [0; 91];
        for hrp in [b"".as_slice(), b" ", b"\x7f", b"\x80", b"aB", &[b'a'; 84]] {
            assert!(
                encode_words(variant, hrp, &[], &mut buf).is_err(),
                "{hrp:?}"
            );
        }
        for hrp in [b"!1~".as_slice(), &[b'1'; 83]] {
            let len = hrp.len() + 7;
            assert!(encode_words(variant, hrp, &[], &mut buf[..len - 1]).is_err());
            let wire = encode_words(variant, hrp, &[], &mut buf[..len]).expect("valid HRP");
            assert_eq!(decode_words(hrp, wire, &mut []), Ok((variant, &[][..])));
        }
        let wire = encode_words(variant, b"[", &[], &mut buf).expect("punctuation in HRP");
        assert!(decode_words(b"{", wire, &mut []).is_err());

        let words = [31; 82];
        assert!(encode_words(variant, b"a", &[31; 83], &mut buf).is_err());
        assert!(encode_words(variant, b"a", &words, &mut buf[..89]).is_err());
        let wire = encode_words(variant, b"a", &words, &mut buf[..90]).expect("90 characters");
        assert!(decode_words(b"a", wire, &mut [0; 81]).is_err());
        assert!(decode_words(b"b", wire, &mut [0; 82]).is_err());
        assert_eq!(
            decode_words(b"A", wire, &mut [0; 82]).expect("case-insensitive expected HRP"),
            (variant, &words[..])
        );

        let wire = encode_words(variant, b"ab1c", &[], &mut buf)
            .expect("interior separator")
            .to_vec();
        for index in [0, 3] {
            let mut mixed = wire.clone();
            mixed[index].make_ascii_uppercase();
            assert!(decode_words(b"ab1c", &mixed, &mut []).is_err());
        }
        assert!(decode_words(b"ab", &wire, &mut [0; 82]).is_err());
    }
}

#[test]
fn byte_codec_matches_msb_first_regrouping_at_every_length() {
    let bytes: Vec<_> = (0u8..52)
        .map(|byte| byte.wrapping_mul(131).wrapping_add(0xa5))
        .collect();
    for variant in VARIANTS {
        for len in 0..=51 {
            let data = &bytes[..len];
            let bits: Vec<_> = data
                .iter()
                .flat_map(|byte| (0..8).rev().map(move |i| (byte >> i) & 1))
                .collect();
            let words: Vec<_> = bits
                .chunks(5)
                .map(|chunk| chunk.iter().fold(0, |acc, bit| (acc << 1) | bit) << (5 - chunk.len()))
                .collect();

            let mut encoded = [0; 90];
            let wire = encode(variant, b"a", data, &mut encoded).expect("encode bytes");
            assert_eq!(
                encode_words(variant, b"a", &words, &mut [0; 90]).expect("encode words"),
                wire
            );
            let mut buf = [0; 51];
            assert_eq!(decode(b"a", wire, &mut buf[..len]), Ok((variant, data)));
            if len > 0 {
                assert!(decode(b"a", wire, &mut buf[..len - 1]).is_err());
            }
        }
        assert!(encode(variant, b"a", &bytes, &mut [0; 92]).is_err());
    }
}

#[test]
fn byte_decoder_requires_canonical_padding() {
    for variant in VARIANTS {
        for nwords in 1..=16 {
            let trailing_bits = (nwords * 5) % 8;
            for last in 0u8..32 {
                let mut words = [0; 16];
                words[nwords - 1] = last;
                let mut buf = [0; 90];
                let wire = encode_words(variant, b"a", &words[..nwords], &mut buf)
                    .expect("valid checksum independent of padding");
                let has_zero_padding = last & ((1 << trailing_bits) - 1) == 0;
                assert_eq!(
                    decode(b"a", wire, &mut [0; 10]).is_ok(),
                    trailing_bits < 5 && has_zero_padding,
                    "{nwords} symbols ending in {last}"
                );
            }
        }
    }
}

#[test]
fn framing_is_explicit() {
    for sep in [0, b' ', b'q', b'0', b'A', 127, 255] {
        assert!(Codec::new(sep, 128).is_none());
        assert!(Codec::unbounded(sep).is_none());
    }
    assert!(Codec::new(b':', 7).is_none());
    let colon = Codec::new(b':', 8).unwrap();
    let mut buf = [0; 8];
    // BIP 350's first example with only the separator changed.
    assert_eq!(
        colon.encode(Variant::Bech32m, b"a", &[], &mut buf),
        Ok(&b"a:lqfn3a"[..])
    );
    assert!(colon.decode(b"a", b"a1lqfn3a", &mut []).is_err());
    assert!(decode(b"a", &buf, &mut []).is_err());

    // CryptoURI 0.4 combination key. The HRP contains several separators.
    let hrp = b"crypto:sec:key:hkdfsha256+aes256gcm";
    let legacy = b"crypto:sec:key:hkdfsha256+aes256gcm:pv9skzctpv9skzctpv9skzctpv9skzctpv9skzctpv9skzctpv9sxm0sk0";
    let codec = Codec::new(b':', 94).unwrap();
    let mut out = [0; 32];
    assert_eq!(
        codec.decode(hrp, legacy, &mut out),
        Ok((Variant::Bech32, &[11; 32][..]))
    );
    assert!(codec.decode(&[b'a'; 84], legacy, &mut out).is_err());
    assert!(
        codec
            .encode(Variant::Bech32m, &[b'a'; 84], &[], &mut [0; 94])
            .is_err()
    );
}

#[test]
fn extended_boundaries_and_padding() {
    let hrp = b"crypto-sig-ed25519";
    let codec = Codec::new(b'-', 128).unwrap();
    let smaller = Codec::new(b'-', 127).unwrap();
    let input = [0xa5; 64];
    let mut buf = [0; 129];
    for variant in VARIANTS {
        assert!(smaller.encode(variant, hrp, &input, &mut buf).is_err());
        assert!(codec.encode(variant, hrp, &input, &mut buf[..127]).is_err());
        let wire = codec.encode(variant, hrp, &input, &mut buf).unwrap();
        assert_eq!(wire.len(), 128);
        let mut dst = [0; 64];
        assert!(smaller.decode(hrp, wire, &mut dst).is_err());
        assert!(codec.decode(hrp, wire, &mut dst[..63]).is_err());
        assert_eq!(codec.decode(hrp, wire, &mut dst), Ok((variant, &input[..])));
        let upper = wire.to_ascii_uppercase();
        assert_eq!(
            codec.decode(hrp, &upper, &mut dst),
            Ok((variant, &input[..]))
        );

        // 103 words hold 515 bits. The last three are padding. Change one
        // and recompute the checksum to test byte decoding independently.
        let mut words = [0; 103];
        codec.decode_words(hrp, wire, &mut words).unwrap();
        words[102] |= 1;
        let padded = codec.encode_words(variant, hrp, &words, &mut buf).unwrap();
        assert!(codec.decode(hrp, padded, &mut dst).is_err());
        assert!(codec.decode_words(hrp, padded, &mut words).is_ok());
    }
}

#[test]
fn long_strings_keep_standard_limits_separate() {
    let mut buf = [0; 1024];
    let extended = Codec::new(b'1', buf.len()).unwrap();
    for len in [51, 52, 64, 256, 635] {
        let bytes = vec![0x81; len];
        let wire = extended
            .encode(Variant::Bech32m, b"a", &bytes, &mut buf)
            .unwrap();
        assert_eq!(wire.len(), 8 + (8 * len).div_ceil(5));
        let mut out = vec![0; len];
        assert_eq!(decode(b"a", wire, &mut out).is_ok(), wire.len() <= 90);
        assert_eq!(
            extended.decode(b"a", wire, &mut out),
            Ok((Variant::Bech32m, bytes.as_slice()))
        );
        let mut damaged = wire.to_vec();
        let last = damaged.last_mut().unwrap();
        *last = if *last == b'q' { b'p' } else { b'q' };
        assert!(extended.decode(b"a", &damaged, &mut out).is_err());
    }
}

#[test]
fn unbounded_lengths() {
    let codec = Codec::unbounded(b':').unwrap();
    let hrp = [b'x'; 257];
    let data: Vec<_> = (0..=255).cycle().take(8192).collect();
    let word_count = (8 * data.len()).div_ceil(5);
    let len = codec.encoded_len(hrp.len(), data.len()).unwrap();
    assert_eq!(len, hrp.len() + 1 + word_count + 6);
    let mut text = vec![0; len];
    let mut dst = vec![0; data.len()];
    let mut words = vec![0; word_count];
    let bounded = Codec::new(b':', len).unwrap();
    for variant in VARIANTS {
        assert!(codec.encode(variant, b"", &data, &mut text).is_err());
        assert!(bounded.encode(variant, &hrp, &data, &mut text).is_err());
        assert!(
            codec
                .encode(variant, &hrp, &data, &mut text[..len - 1])
                .is_err()
        );
        let wire = codec.encode(variant, &hrp, &data, &mut text).unwrap();
        if variant == Variant::Bech32m {
            // Independent known answer for the 257-byte HRP and 8192-byte input.
            assert_eq!(&wire[len - 6..], b"96r448");
        }
        assert!(bounded.decode(&hrp, wire, &mut dst).is_err());
        assert_eq!(codec.decode(&hrp, wire, &mut dst), Ok((variant, &data[..])));
        assert_eq!(
            codec.decode_variant(variant, &hrp, wire, &mut dst),
            Ok(&data[..])
        );
        assert_eq!(
            codec.decode_words(&hrp, wire, &mut words).unwrap().0,
            variant
        );
        let mut second = vec![0; len];
        assert_eq!(
            codec.encode_words(variant, &hrp, &words, &mut second),
            Ok(wire)
        );
    }
}

#[test]
fn encoded_len_checks_slice_bounds() {
    let codec = Codec::unbounded(b'1').unwrap();
    assert_eq!(codec.encoded_len(0, 0), None);
    assert_eq!(codec.encoded_len(1, 0), Some(8));
    assert_eq!(Codec::STANDARD.encoded_len(1, 51), Some(90));
    assert_eq!(Codec::STANDARD.encoded_len(1, 52), None);
    assert_eq!(codec.encoded_len(1, 52), Some(92));
    assert_eq!(codec.encoded_len(usize::MAX, 0), None);
    assert_eq!(codec.encoded_len(1, usize::MAX), None);
    assert_eq!(codec.encoded_len(isize::MAX as usize, 0), None);

    // Each group gives five input bytes and eight output symbols. Pick
    // enough groups to overflow a usize bit count while both slices fit.
    let groups = usize::MAX / 40 + 1;
    assert_eq!(codec.encoded_len(1, groups * 5), Some(groups * 8 + 8));
}

#[test]
fn required_variant_checks_all_errors() {
    let codec = Codec::STANDARD;
    let mut text = [0; 90];
    let mut dst = [0; 1];
    for variant in VARIANTS {
        let wire = codec.encode(variant, b"a", &[1], &mut text).unwrap();
        for required in VARIANTS {
            assert_eq!(
                codec.decode_variant(required, b"a", wire, &mut dst).is_ok(),
                required == variant
            );
        }
        assert!(codec.decode_variant(variant, b"b", wire, &mut dst).is_err());

        // Two words carry a byte and two bits of padding. The checksum
        // here is valid for these words, but the low bits must be zero.
        let padded = codec
            .encode_words(variant, b"a", &[0, 1], &mut text)
            .unwrap();
        assert!(
            codec
                .decode_variant(variant, b"a", padded, &mut dst)
                .is_err()
        );
    }
}
