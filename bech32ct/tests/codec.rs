//! Generic checksum vectors from BIP 173 and BIP 350. See LICENSE-BIP for their license.

use bech32ct::{Variant, decode, decode_words, encode, encode_words};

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
        for first in [b'a', b'A'] {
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
