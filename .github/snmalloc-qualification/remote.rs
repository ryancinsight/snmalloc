use snmalloc_rs::SnMalloc;
use std::{hint::black_box, sync::mpsc::sync_channel, thread, time::Instant};
#[global_allocator]
static ALLOCATOR: SnMalloc = SnMalloc;
fn main() {
    const OWNERS: u32 = 64;
    const BATCHES: u32 = 64;
    const SLOTS: u32 = 256;
    let start = Instant::now();
    let sum = thread::scope(|s| {
        let (send, recv) = sync_channel::<Vec<Vec<u8>>>(2);
        let receiver = s.spawn(move || {
            recv.into_iter().flatten().map(|v| {
                let sample = u64::from(v[0]) + u64::from(v[v.len()-1]);
                drop(black_box(v));
                sample
            }).sum::<u64>()
        });
        for seed in 0..OWNERS {
            let peer = send.clone();
            s.spawn(move || {
                for batch in 0..BATCHES {
                    let payload = (0..SLOTS).map(|i| {
                        let n = 16usize << ((i+batch)%6);
                        let mut v = Vec::with_capacity(n);
                        v.resize(n, (i ^ batch ^ seed) as u8);
                        v
                    }).collect();
                    peer.send(payload).unwrap();
                }
            }).join().unwrap();
        }
        drop(send);
        receiver.join().unwrap()
    });
    let expected: u64 = (0..OWNERS).flat_map(|s| (0..BATCHES).map(move |b| (s,b)))
        .map(|(s,b)| (0..SLOTS).map(|i| u64::from((i^s^b) as u8)*2).sum::<u64>()).sum();
    let elapsed = start.elapsed();
    assert_eq!(sum, expected);
    println!("{sum} {:.4}", elapsed.as_nanos() as f64 / f64::from(OWNERS*BATCHES*SLOTS));
}
