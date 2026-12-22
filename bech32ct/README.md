# bech32ct

[![Build status](https://github.com/iqlusioninc/crates/actions/workflows/bech32ct.yml/badge.svg)](https://github.com/iqlusioninc/crates/actions/workflows/bech32ct.yml)

Allocation-free, `no_std` Rust encoding and decoding for [Bech32 (BIP 173)]
and [Bech32m (BIP 350)]. Both formats use the same alphabet and polymod.
The `Variant` selects the checksum constant.

```rust
use bech32ct::{Variant, decode, encode};

let mut text = [0; bech32ct::MAX_LEN];
let encoded = encode(Variant::Bech32m, b"key", &[0xde, 0xad, 0xbe, 0xef], &mut text)?;
let mut bytes = [0; 4];
let (variant, payload) = decode(b"key", encoded, &mut bytes)?;
assert_eq!(variant, Variant::Bech32m);
assert_eq!(payload, [0xde, 0xad, 0xbe, 0xef]);
# Ok::<(), bech32ct::Error>(())
```

Use `encode_words` and `decode_words` for protocols that define their own
five-bit fields, including a Segwit witness version. The byte API uses MSB-first
regrouping and checks for canonical zero padding. Applications enforce their
own payload rules. When the protocol specifies a checksum variant, use
`Codec::decode_variant` to check it together with the syntax and padding.
Encoding always emits lowercase ASCII. Decoding also accepts all-uppercase
strings. All results borrow the caller's buffer. Treat its contents as
unspecified on error.

## Other protocols

The free functions use `Codec::STANDARD`, with separator `1` and a 90-character
limit. Use `Codec::new(separator, max_len)` to select a different separator
or total length limit while keeping the 1 to 83 character human-readable
part (HRP). The total includes the HRP, separator, and six check symbols.

For protocols without a maximum HRP or total length, use `Codec::unbounded`.
The HRP still needs at least one graphic ASCII character. For example, 256
bytes need 410 five-bit words, or 424 characters with the framing below.

```rust
use bech32ct::{Codec, Variant};

let codec = Codec::unbounded(b':').unwrap();
let hrp = b"example";
let input = [42; 256];
let mut text = [0; 424];
assert_eq!(codec.encoded_len(hrp.len(), input.len()), Some(text.len()));
let encoded = codec.encode(Variant::Bech32m, hrp, &input, &mut text)?;
let mut out = [0; 256];
let bytes = codec.decode_variant(Variant::Bech32m, hrp, encoded, &mut out)?;
assert_eq!(bytes, input);
# Ok::<(), bech32ct::Error>(())
```

Both extensions take linear time and constant scratch space. The caller
supplies the output buffer and can enforce resource limits before allocation.
The checksum covers the HRP and payload. The decoder checks the separator
separately. The BIPs' error detection guarantees apply only within their
specified lengths.

## Timing model

The input and buffer lengths, expected HRP length (hence the position of the
separator), framing parameters, choice of API, and any caller-selected
checksum variant are public. The decoder reveals success or failure.
When detecting the variant automatically, it also returns the variant on
success.

For a given public layout, the implementation aims for data-independent
control flow and memory access up to this final decision, including for
malformed characters, mixed case, and bad padding.

The alphabet is packed into eight-byte groups at compile time. Bit masks
select between groups, then three fixed shifts and selects extract the wanted
byte. The inverse uses the same network and an extra bit to distinguish
letters from digits. Polymod applies all five generator masks on every step.
Passing the expected HRP lets the decoder check the separator directly and
accumulate errors across the full input. The HRP itself may contain the
separator.

This is a best-effort software property of optimized builds. Compiler
transformations and instruction timing on the target CPU matter.

On x86-64 Linux, `cargo run --release -p bech32ct --example trace_check`
compares Valgrind Lackey instruction and memory-address traces across pairs of
equal-length inputs. It exercises byte and word APIs, including fixed-variant
decoding, and checks that a deliberately input-indexed load produces different
traces. Run `cargo test --release -p bech32ct` for functional tests, including
the generic vectors from both BIPs.

The [`cargo checkct`] drivers target optimized Thumb-1, Thumb-2, RV32IMAC,
AArch64, and x86-64 binaries. They check the four standard free functions for
secret-dependent branches, memory addresses, and division operands at selected
public lengths, including a 32-byte payload. Valid decode cases derive the
checksum from a secret payload and a public variant. Invalid cases keep the
result at `Err` while varying the contents and position of the error. With
BINSEC on your path, install the RustCrypto fork for AArch64 support and run
the checks from the repository root.

```sh
cargo install --locked --git https://github.com/RustCrypto/cargo-checkct \
    --rev 9d24b5e2c27d7c14f436d1f381d0f56f991ac60d cargo-checkct
cargo checkct run --dir bech32ct --timeout 120 --checks control-flow,memory-access,dividend,divisor
```

[Bech32 (BIP 173)]: https://bips.dev/173/
[Bech32m (BIP 350)]: https://bips.dev/350/
[`cargo checkct`]: https://github.com/RustCrypto/cargo-checkct
