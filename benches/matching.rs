use criterion::{Criterion, criterion_group, criterion_main};
use transactor::{
    event::Delete,
    matching_engine,
    types::{Price, Quantity},
};

pub fn criterion_benchmark(c: &mut Criterion) {
    c.bench_function("no matches", |b| {
        let mut idx = 1;

        let outgoing_band = disruptor::build_single_producer(
            2048,
            || transactor::event::Event::Delete(Delete { id: 0 }),
            disruptor::BusySpinWithSpinLoopHint,
        )
        .handle_events_with(|_, _, _| ())
        .build();

        let mut me = matching_engine::MatchingEngine::new(outgoing_band);

        b.iter(|| {
            me.place(
                idx,
                Price(100),
                Quantity(100),
                transactor::event::Side::Buy,
                Quantity(0),
            );

            idx += 1;

            me.place(
                idx,
                Price(110),
                Quantity(100),
                transactor::event::Side::Sell,
                Quantity(0),
            );
            me.update(idx, None, Some(Quantity(50)));
            me.update(idx, Some(Price(150)), None);
            me.update(idx, None, Some(Quantity(150)));
            me.update(idx, Some(Price(70)), None);
            me.delete(idx);

            idx += 1;
        });
    });
}

criterion_group!(benches, criterion_benchmark);
criterion_main!(benches);
