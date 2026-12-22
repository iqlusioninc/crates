//! Compare Valgrind Lackey traces for pairs of valid inputs, invalid inputs,
//! and an intentionally data-dependent control. Run on x86-64 Linux with
//! `cargo run --release -p bech32ct --example trace_check`.
use bech32ct::{Codec, Variant};
use core::{
    hint::black_box,
    sync::atomic::{AtomicU8, Ordering},
};
use std::{
    env,
    io::{BufRead, BufReader},
    process::{Command, Stdio},
};

static START: AtomicU8 = AtomicU8::new(0);
static END: AtomicU8 = AtomicU8::new(0);
const LAYOUTS: [(usize, usize); 7] = [
    (1, 0),
    (3, 1),
    (3, 32),
    (33, 20),
    (79, 2),
    (18, 64),
    (84, 96),
];

/// Atomic loads mark the part of the machine-code trace to compare.
#[inline(never)]
fn record<T>(f: impl FnOnce() -> T) {
    black_box(black_box(&START).load(Ordering::Relaxed));
    black_box(f());
    black_box(black_box(&END).load(Ordering::Relaxed));
}

fn exercise(case: u8) {
    println!(
        "markers {:08x} {:08x}",
        START.as_ptr() as usize,
        END.as_ptr() as usize
    );
    // The low bit selects the left or right member of each pair.
    let right = case & 1 != 0;
    if case >= 4 {
        // Positive control: two distinct addresses must produce distinct traces.
        let array = black_box([1, 2]);
        let index = black_box(usize::from(right));
        record(|| black_box(&array)[index]);
        return;
    }
    let invalid = case >= 2;
    for variant in [Variant::Bech32, Variant::Bech32m] {
        for (hrp_len, payload_len) in LAYOUTS {
            let codec = match payload_len {
                96 => Codec::unbounded(b':').unwrap(),
                64 => Codec::new(b':', 128).unwrap(),
                _ => Codec::STANDARD,
            };
            let hrp = [if right { b'1' } else { b'h' }; 84];
            let hrp = &hrp[..hrp_len];
            let mut input = [if right { 29 } else { 0 }; 96];
            let input = &mut input[..payload_len];
            let mut text = [0; 256];
            let mut out = [0; 256];

            // For the fixed-variant decoder, give the left input a valid
            // residue but a bad separator (outside the checksum). The right
            // input has valid syntax but the other variant's residue.
            let wire_variant = if invalid && right {
                match variant {
                    Variant::Bech32 => Variant::Bech32m,
                    Variant::Bech32m => Variant::Bech32,
                }
            } else {
                variant
            };
            let len = codec
                .encode(wire_variant, hrp, input, &mut text)
                .expect("valid test input")
                .len();
            let mut expected = [0; 84];
            let expected = &mut expected[..hrp_len];
            expected.copy_from_slice(hrp);

            if invalid && !right {
                text[hrp_len] = 0xff;
            }
            record(|| codec.decode_variant(variant, hrp, &text[..len], &mut out));

            // The auto-detecting decoder accepts both variants, so give it
            // a syntax error in both inputs at different positions.
            if invalid {
                text[if right { len - 1 } else { hrp_len }] = 0xff;
                expected[if right { 0 } else { hrp_len - 1 }] = 0xff;
            }
            record(|| codec.encode(variant, expected, input, &mut out));
            record(|| codec.decode(hrp, &text[..len], &mut out));
            record(|| codec.decode_words(hrp, &text[..len], &mut out));
            if invalid && payload_len > 0 {
                input[if right { 0 } else { payload_len - 1 }] = 0xff;
            }
            record(|| codec.encode_words(variant, expected, input, &mut out));
        }
    }
}

// Only records between the markers contribute to the trace. Each records an
// instruction or a memory access (kind, address and width).
fn trace(case: u8) -> Vec<u8> {
    let mut child = Command::new("valgrind")
        .args(["--tool=lackey", "--trace-mem=yes", "--log-fd=1"])
        .arg(env::current_exe().expect("locate trace executable"))
        .arg(case.to_string())
        .stdout(Stdio::piped())
        .spawn()
        .expect("Valgrind must be installed");
    let mut reader = BufReader::new(child.stdout.take().expect("piped child output"));
    let mut buf = String::new();
    let (mut start, mut end) = (String::new(), String::new());
    let mut active = false;
    let mut count = 0;
    let mut events = Vec::new();
    while reader.read_line(&mut buf).expect("read Lackey trace") != 0 {
        if let Some(addrs) = buf.strip_prefix("markers ") {
            let (a, b) = addrs
                .trim_end()
                .split_once(' ')
                .expect("two marker addresses");
            start = format!(" L {a},1\n");
            end = format!(" L {b},1\n");
        } else if buf == start {
            assert!(!active);
            active = true;
        } else if buf == end {
            assert!(active);
            active = false;
            count += 1;
            events.push(b'\n');
        } else if active {
            events.extend_from_slice(buf.as_bytes());
        }
        buf.clear();
    }
    assert!(child.wait().expect("wait for Valgrind").success());
    assert!(!active);
    assert_eq!(count, if case >= 4 { 1 } else { 2 * LAYOUTS.len() * 5 });
    events
}

fn main() {
    if let Some(arg) = env::args().nth(1) {
        return exercise(arg.parse().expect("numeric case"));
    }
    assert!(trace(4) != trace(5), "positive control");
    assert!(trace(0) == trace(1), "valid inputs");
    assert!(trace(2) == trace(3), "invalid inputs");
    println!("Valid and invalid input pairs produced matching instruction and address traces.");
}
