//! Header decoding: zip2 master (hand-written `unsafe trait Pod`) against the zerocopy branch.
use std::hint::black_box;
use std::time::Instant;

use zip_new::unstable::format::blocks as new;
use zip_old::unstable::format::blocks as old;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

#[inline(never)]
fn old_central(bytes: &[u8; 46]) -> Option<old::ZipCentralEntryBlock> {
    old::ZipCentralEntryBlock::parse(&mut &bytes[..]).ok()
}

#[inline(never)]
fn new_central(bytes: &[u8; 46]) -> Option<new::ZipCentralEntryBlock> {
    new::ZipCentralEntryBlock::parse(&mut &bytes[..]).ok()
}

#[inline(never)]
fn old_local(bytes: &[u8; 30]) -> Option<old::ZipLocalEntryBlock> {
    old::ZipLocalEntryBlock::parse(&mut &bytes[..]).ok()
}

#[inline(never)]
fn new_local(bytes: &[u8; 30]) -> Option<new::ZipLocalEntryBlock> {
    new::ZipLocalEntryBlock::parse(&mut &bytes[..]).ok()
}

macro_rules! same {
    ($o:expr, $n:expr, [$($f:ident),+]) => {
        match ($o, $n) {
            (Some(o), Some(n)) => { $(let (a, b) = (o.$f, n.$f); assert_eq!(a, b, stringify!($f));)+ }
            (None, None) => {}
            _ => panic!("one accepted and the other rejected"),
        }
    };
}

fn time(label: &str, rounds: usize, n: u64, mut old_f: impl FnMut(), mut new_f: impl FnMut()) {
    let (mut o, mut w) = (Vec::new(), Vec::new());
    for _ in 0..rounds {
        let t = Instant::now();
        for _ in 0..n { old_f(); }
        o.push(t.elapsed().as_secs_f64() * 1e9 / n as f64);
        let t = Instant::now();
        for _ in 0..n { new_f(); }
        w.push(t.elapsed().as_secs_f64() * 1e9 / n as f64);
    }
    o.sort_by(f64::total_cmp);
    w.sort_by(f64::total_cmp);
    println!(
        "{label}: master min {:.2} ns, median {:.2} ns | zerocopy min {:.2} ns, median {:.2} ns | median ratio {:.3}",
        o[0], o[rounds / 2], w[0], w[rounds / 2], w[rounds / 2] / o[rounds / 2]
    );
}

fn main() {
    // Same answers on random input, including damaged signatures.
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    for _ in 0..1_000_000 {
        let mut c = [0u8; 46];
        let mut l = [0u8; 30];
        c.iter_mut().for_each(|b| *b = rng.next() as u8);
        l.iter_mut().for_each(|b| *b = rng.next() as u8);
        if rng.next() % 8 != 0 {
            c[..4].copy_from_slice(b"PK\x01\x02");
            l[..4].copy_from_slice(b"PK\x03\x04");
        }
        same!(old_central(&c), new_central(&c), [version_made_by, version_to_extract, flags, compression_method,
            last_mod_time, last_mod_date, crc32, compressed_size, uncompressed_size, file_name_length,
            extra_field_length, file_comment_length, disk_number, internal_file_attributes,
            external_file_attributes, offset]);
        same!(old_local(&l), new_local(&l), [version_made_by, flags, compression_method, last_mod_time,
            last_mod_date, crc32, compressed_size, uncompressed_size, file_name_length, extra_field_length]);
    }
    println!("differential: 2,000,000 random headers, identical results");

    let mut c = [7u8; 46];
    c[..4].copy_from_slice(b"PK\x01\x02");
    let mut l = [7u8; 30];
    l[..4].copy_from_slice(b"PK\x03\x04");
    time("central header", 41, 5_000_000, || { black_box(old_central(black_box(&c))); }, || { black_box(new_central(black_box(&c))); });
    time("local header", 41, 5_000_000, || { black_box(old_local(black_box(&l))); }, || { black_box(new_local(black_box(&l))); });
}
