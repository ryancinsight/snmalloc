use std::{alloc::{GlobalAlloc, Layout}, hint::black_box, time::Instant};
use snmalloc_rs::SnMalloc;
fn main() {
    const COUNT: usize = 25_600_000;
    const BATCH: usize = 256;
    let mut slots = [std::ptr::null_mut::<u8>(); BATCH];
    let sizes = [16_usize, 32, 64, 128, 256, 512, 1024, 4096];
    let layouts = sizes.map(|n| Layout::from_size_align(n, 16).unwrap());
    let t = Instant::now();
    let mut checksum = 0_u64;
    for batch in 0..COUNT/BATCH {
        for (i, p) in slots.iter_mut().enumerate() {
            let layout = layouts[(i + batch) % layouts.len()];
            *p = unsafe { SnMalloc.alloc(black_box(layout)) };
            assert!(!p.is_null() && ((*p as usize) & 15) == 0);
            unsafe { (*p).write_volatile((i ^ batch) as u8); }
        }
        for (i, p) in slots.iter().rev().enumerate() {
            let index = BATCH - 1 - i;
            checksum += u64::from(unsafe { p.read_volatile() });
            unsafe { SnMalloc.dealloc(black_box(*p), layouts[(index + batch) % layouts.len()]); }
        }
    }
    let ns = t.elapsed().as_nanos() as f64 / COUNT as f64;
    println!("{checksum} {ns:.4}");
}
