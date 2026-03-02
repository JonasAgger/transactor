use std::time::{Duration, Instant};

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use transactor::{
    event::{Delete, Event, Side},
    matching_engine::MatchingEngine,
    types::{Price, Quantity},
};

fn make_engine() -> MatchingEngine {
    let out = disruptor::build_single_producer(
        2048,
        || Event::Delete(Delete { id: 0 }),
        disruptor::BusySpinWithSpinLoopHint,
    )
    .handle_events_with(|_, _, _| ())
    .build();
    MatchingEngine::new(out)
}

/// Place N resting buy orders then delete them all — no matching, measures book
/// insertion and deletion only.
fn bench_place_cancel(c: &mut Criterion) {
    let mut group = c.benchmark_group("place_cancel");
    group.measurement_time(Duration::from_secs(10));
    group.warm_up_time(Duration::from_secs(3));
    group.sample_size(200);

    for &n in &[1usize, 10, 100] {
        group.bench_with_input(BenchmarkId::from_parameter(n), &n, |b, &n| {
            let mut me = make_engine();
            let mut seq: i64 = 1;

            b.iter_custom(|iters| {
                let mut total = Duration::ZERO;
                for x in 0..iters {
                    let start = Instant::now();
                    for i in 0..n as i64 {
                        me.place(seq + i, Price(100), Quantity(100), Side::Buy, Quantity(0));
                    }
                    for i in 0..n as i64 {
                        me.delete(seq + i);
                    }
                    total += start.elapsed();
                    seq += n as i64;
                }
                total
            });
        });
    }

    group.finish();
}

/// N immediate 1:1 matches: each iteration places a buy and a crossing sell
/// that fully consume each other.
fn bench_single_match(c: &mut Criterion) {
    let mut group = c.benchmark_group("single_match");
    group.measurement_time(Duration::from_secs(10));
    group.warm_up_time(Duration::from_secs(3));
    group.sample_size(200);

    for &n in &[1usize, 10, 100] {
        group.bench_with_input(BenchmarkId::from_parameter(n), &n, |b, &n| {
            let mut me = make_engine();
            let mut seq: i64 = 1;

            b.iter_custom(|iters| {
                let mut total = Duration::ZERO;
                for _ in 0..iters {
                    let start = Instant::now();
                    for i in 0..n as i64 {
                        me.place(
                            seq + i * 2,
                            Price(100),
                            Quantity(100),
                            Side::Buy,
                            Quantity(0),
                        );
                        me.place(
                            seq + i * 2 + 1,
                            Price(100),
                            Quantity(100),
                            Side::Sell,
                            Quantity(0),
                        );
                    }
                    total += start.elapsed();
                    seq += n as i64 * 2;
                }
                total
            });
        });
    }

    group.finish();
}

/// N resting orders all at the same price level; one aggressor order sweeps
/// the entire level in a single call.  Setup is excluded from timing.
fn bench_sweep_single_level(c: &mut Criterion) {
    let mut group = c.benchmark_group("sweep_single_level");
    group.measurement_time(Duration::from_secs(10));
    group.warm_up_time(Duration::from_secs(3));
    group.sample_size(200);

    for &n in &[1usize, 5, 10, 50] {
        group.bench_with_input(BenchmarkId::from_parameter(n), &n, |b, &n| {
            let mut me = make_engine();
            let mut seq: i64 = 1;

            b.iter_custom(|iters| {
                let mut total = Duration::ZERO;
                for _ in 0..iters {
                    // Setup (not timed): place N resting buys at the same price.
                    for i in 0..n as i64 {
                        me.place(seq + i, Price(100), Quantity(100), Side::Buy, Quantity(0));
                    }
                    let aggressor = seq + n as i64;
                    seq += n as i64 + 1;

                    // Measured: one sell sweeps the whole level.
                    let start = Instant::now();
                    me.place(
                        aggressor,
                        Price(100),
                        Quantity(n as u64 * 100),
                        Side::Sell,
                        Quantity(0),
                    );
                    total += start.elapsed();
                }
                total
            });
        });
    }

    group.finish();
}

/// N resting orders each sitting at a distinct price level; one aggressor
/// sweeps across all levels.  Setup is excluded from timing.
fn bench_sweep_multi_level(c: &mut Criterion) {
    let mut group = c.benchmark_group("sweep_multi_level");
    group.measurement_time(Duration::from_secs(10));
    group.warm_up_time(Duration::from_secs(3));
    group.sample_size(200);

    for &n in &[1usize, 5, 10, 20] {
        group.bench_with_input(BenchmarkId::from_parameter(n), &n, |b, &n| {
            let mut me = make_engine();
            let mut seq: i64 = 1;

            b.iter_custom(|iters| {
                let mut total = Duration::ZERO;
                for _ in 0..iters {
                    // Setup (not timed): one buy at each of N distinct prices.
                    for i in 0..n as i64 {
                        me.place(
                            seq + i,
                            Price(100 + i),
                            Quantity(100),
                            Side::Buy,
                            Quantity(0),
                        );
                    }
                    let aggressor = seq + n as i64;
                    seq += n as i64 + 1;

                    // Measured: one sell sweeps all N levels (best bid first).
                    let start = Instant::now();
                    me.place(
                        aggressor,
                        Price(80),
                        Quantity(n as u64 * 100),
                        Side::Sell,
                        Quantity(0),
                    );
                    total += start.elapsed();
                }
                total
            });
        });
    }

    group.finish();
}

/// Update fast path: reduce quantity on a resting order without changing price.
/// This skips the delete+reinsert and only patches the order and level qty.
fn bench_update_qty_reduction(c: &mut Criterion) {
    let mut group = c.benchmark_group("update_qty_reduction");
    group.measurement_time(Duration::from_secs(10));
    group.warm_up_time(Duration::from_secs(3));
    group.sample_size(200);

    for &n in &[1usize, 10, 100] {
        group.bench_with_input(BenchmarkId::from_parameter(n), &n, |b, &n| {
            let mut me = make_engine();
            let mut seq: i64 = 1;

            b.iter_custom(|iters| {
                let mut total = Duration::ZERO;
                for _ in 0..iters {
                    // Setup: place N resting buys.
                    for i in 0..n as i64 {
                        me.place(seq + i, Price(100), Quantity(200), Side::Buy, Quantity(0));
                    }

                    // Measured: reduce qty on each order (fast path, no requeue).
                    let start = Instant::now();
                    for i in 0..n as i64 {
                        me.update(seq + i, None, Some(Quantity(100)));
                    }
                    total += start.elapsed();

                    // Cleanup: delete all resting orders.
                    for i in 0..n as i64 {
                        me.delete(seq + i);
                    }
                    seq += n as i64;
                }
                total
            });
        });
    }

    group.finish();
}

/// Update slow path: reprice a resting order (triggers a full delete + reinsert
/// at the new price level, which may require creating a new level node).
fn bench_update_reprice(c: &mut Criterion) {
    let mut group = c.benchmark_group("update_reprice");
    group.measurement_time(Duration::from_secs(10));
    group.warm_up_time(Duration::from_secs(3));
    group.sample_size(200);

    for &n in &[1usize, 10, 100] {
        group.bench_with_input(BenchmarkId::from_parameter(n), &n, |b, &n| {
            let mut me = make_engine();
            let mut seq: i64 = 1;

            b.iter_custom(|iters| {
                let mut total = Duration::ZERO;
                for _ in 0..iters {
                    // Setup: place N resting buys at price 100.
                    for i in 0..n as i64 {
                        me.place(seq + i, Price(100), Quantity(100), Side::Buy, Quantity(0));
                    }

                    // Measured: reprice each order (slow path: delete + reinsert).
                    let start = Instant::now();
                    for i in 0..n as i64 {
                        me.update(seq + i, Some(Price(50 + i)), None);
                    }
                    total += start.elapsed();

                    // Cleanup: delete all resting orders.
                    for i in 0..n as i64 {
                        me.delete(seq + i);
                    }
                    seq += n as i64;
                }
                total
            });
        });
    }

    group.finish();
}

/// Stress test: place N buys then N crossing sells in alternating rounds.
/// Measures the full round-trip throughput under continuous two-sided flow.
fn bench_stress_two_sided(c: &mut Criterion) {
    let mut group = c.benchmark_group("stress_two_sided");
    group.measurement_time(Duration::from_secs(10));
    group.warm_up_time(Duration::from_secs(3));
    group.sample_size(100);

    for &n in &[100usize, 1000] {
        group.bench_with_input(BenchmarkId::from_parameter(n), &n, |b, &n| {
            let mut me = make_engine();
            let mut seq: i64 = 1;

            b.iter_custom(|iters| {
                let mut total = Duration::ZERO;
                for _ in 0..iters {
                    let start = Instant::now();
                    for i in 0..n as i64 {
                        me.place(seq + i, Price(100), Quantity(100), Side::Buy, Quantity(0));
                    }
                    for i in 0..n as i64 {
                        me.place(
                            seq + n as i64 + i,
                            Price(100),
                            Quantity(100),
                            Side::Sell,
                            Quantity(0),
                        );
                    }
                    total += start.elapsed();
                    seq += n as i64 * 2;
                }
                total
            });
        });
    }

    group.finish();
}

criterion_group!(
    benches,
    bench_place_cancel,
    bench_single_match,
    bench_sweep_single_level,
    bench_sweep_multi_level,
    bench_update_qty_reduction,
    bench_update_reprice,
    bench_stress_two_sided,
);
criterion_main!(benches);
