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
own payload rules and required checksum variant. Encoding always emits lowercase
ASCII. Decoding also accepts all-uppercase strings. All four functions return
a slice into the caller's buffer. Treat its contents as unspecified on error.

## Timing model

The input and buffer lengths, expected HRP length (hence the position of the
separator), choice of API and encoder variant are public. The decoder also
reveals success or failure and, on success, the verified checksum variant.
For a given public layout, the implementation aims for data-independent
control flow and memory access up to this final decision, including for
malformed characters, mixed case and bad padding.

The alphabet is packed into eight-byte groups at compile time. Bit masks
select between groups, then three fixed shifts and selects extract the wanted
byte. The inverse uses the same network and an extra bit to distinguish
letters from digits. Polymod applies all five generator masks on every step.
Passing the expected HRP lets the decoder check the separator directly and
accumulate errors across the full input. The HRP itself may contain `1`.

This is a best-effort software property of optimized builds. Compiler
transformations and instruction timing on the target CPU matter.

On x86-64 Linux, `cargo run --release -p bech32ct --example trace_check`
compares Valgrind Lackey instruction and memory-address traces across pairs of
equal-length inputs. It exercises all four APIs and checks that a deliberately
input-indexed load produces different traces. Functional tests, including the
generic vectors from both BIPs, run with `cargo test --release -p bech32ct`.

[Bech32 (BIP 173)]: https://bips.dev/173/
[Bech32m (BIP 350)]: https://bips.dev/350/
