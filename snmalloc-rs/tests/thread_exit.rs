use snmalloc_rs::SnMalloc;
use std::{hint::black_box, sync::mpsc, thread};

#[global_allocator]
static ALLOCATOR: SnMalloc = SnMalloc;

#[test]
fn free_on_another_thread_before_and_after_owner_exit() {
    const ROUNDS: u32 = 64;
    let (allocations, received) = mpsc::sync_channel(0);
    let (live_free, live_freed) = mpsc::sync_channel(0);
    let consumer = thread::spawn(move || {
        for seed in 0..ROUNDS {
            for phase in 0..2 {
                let payload: Vec<u32> = received.recv().unwrap();
                assert_eq!(payload.len(), 32 + seed as usize * 13);
                for (i, value) in payload.iter().enumerate() {
                    assert_eq!(*value, seed ^ i as u32);
                }
                // Free on the consumer before the next handoff.
                drop(black_box(payload));
                if phase == 0 {
                    live_free.send(()).unwrap();
                }
            }
        }
    });

    for seed in 0..ROUNDS {
        let (live, freed) = mpsc::sync_channel(0);
        let (acknowledge, released) = mpsc::sync_channel(0);
        let owner = thread::spawn(move || {
            let payload = || (0..32 + seed * 13).map(|i| seed ^ i).collect::<Vec<_>>();
            live.send(payload()).unwrap();
            released.recv().unwrap();
            payload()
        });
        allocations.send(freed.recv().unwrap()).unwrap();
        // Finish the first remote free before the allocating thread exits.
        live_freed.recv().unwrap();
        acknowledge.send(()).unwrap();
        // Free the second allocation only after its owner has exited.
        allocations.send(owner.join().unwrap()).unwrap();
    }

    consumer.join().unwrap();
}
