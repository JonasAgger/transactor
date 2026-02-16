use std::{mem::MaybeUninit, time::Instant};

use disruptor::{Producer, Sequence};
use transactor::event::{Event, Place, Side};
use transactor::matching_engine::MatchingEngine;
use transactor::types::{Price, Quantity};

fn main() {
    println!("Hello, world!");

    let outgoing_band = disruptor::build_single_producer(
        512,
        || unsafe { MaybeUninit::uninit().assume_init() },
        disruptor::BusySpinWithSpinLoopHint,
    )
    .handle_events_and_state_with(Journaler::handle_event, || Journaler {})
    .build();

    let mut producer = disruptor::build_multi_producer(
        512,
        || unsafe { MaybeUninit::uninit().assume_init() },
        disruptor::BusySpinWithSpinLoopHint,
    )
    // .handle_events_and_state_with(Journaler::handle_event, || Journaler {})
    // .and_then()
    .handle_events_and_state_with(MatchingEngine::handle_event, move || {
        MatchingEngine::new(outgoing_band)
    })
    .build();

    // producer.place(100, 250, Side::Buy);
    // producer.place(110, 250, Side::Buy);
    // producer.place(100, 400, Side::Sell);

    // producer.place(150, 750, Side::Sell);
    // producer.place(150, 250, Side::Sell);

    let now = Instant::now();

    for i in 0..100 {
        if i % 2 == 0 {
            for j in 0..100 {
                let price = j * 10;
                producer.place(price, 250, Side::Buy);
            }
        } else {
            for j in 0..100 {
                let price = 1100 - j * 10;
                producer.place(price, 250, Side::Sell);
            }
        }
    }

    println!("Time elapsed: {:?}", now.elapsed());
}

struct Journaler {}

impl Journaler {
    pub fn handle_event(&mut self, event: &Event, seq: Sequence, end_of_batch: bool) {
        return;
        match event {
            Event::Place(place) => todo!(),
            Event::Update(update) => todo!(),
            Event::Delete(delete) => todo!(),
            Event::Deal(deal) => todo!(),
            Event::ExecutionReport(execution_report) => todo!(),
        }
    }
}

trait TestInterface {
    fn place(&mut self, price: i64, qty: u64, side: Side);
}

impl TestInterface for disruptor::MultiProducer<Event, disruptor::SingleConsumerBarrier> {
    fn place(&mut self, price: i64, qty: u64, side: Side) {
        self.publish(|e| {
            *e = Event::Place(Place {
                price: Price(price),
                quantity: Quantity(qty),
                side,
            })
        });
    }
}
