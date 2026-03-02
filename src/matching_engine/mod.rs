mod book;
mod level;
mod order;
mod utils;

use book::Book;
use cli_table::{Cell, Style, Table};
use disruptor::{Producer, Sequence, SingleConsumerBarrier, SingleProducer};
use level::Level;

use crate::{
    alloc::arena_pool::ArenaPool,
    event::{Deal, Event, ExecutionReport, Side},
    matching_engine::{level::Link, order::Order, utils::EventBatch},
    types::{OrderId, Price, Quantity},
};

pub struct MatchingEngine {
    out: SingleProducer<Event, SingleConsumerBarrier>,
    book: Book<ArenaPool<Order>, ArenaPool<Level>>,
    seq: i64,
    deals: usize,
    link_alloc: ArenaPool<Link>,
    event_batch: EventBatch,
}

// impl Drop for MatchingEngine {
//     fn drop(&mut self) {
//         println!("Handled: {}", self.seq);
//         let orders: usize = self
//             .book
//             .buy
//             .iter()
//             .chain(self.book.sell.iter())
//             .map(|x| x.orders.len())
//             .sum();
//         println!("Orders: {}", orders);
//         println!("Deals: {}", self.deals);
//     }
// }

impl MatchingEngine {
    pub fn new(out: SingleProducer<Event, SingleConsumerBarrier>) -> Self {
        Self {
            out,
            book: Book::new(),
            seq: 0,
            deals: 0,
            link_alloc: ArenaPool::new(65565),
            event_batch: EventBatch::new(),
        }
    }

    pub fn report(&self) -> String {
        use std::fmt::Write;
        let mut buf = String::new();
        writeln!(&mut buf, "orders: {}", self.book.order_id.len()).unwrap();
        writeln!(&mut buf, "buys: {}", self.book.buy.len()).unwrap();
        writeln!(&mut buf, "sells: {}", self.book.sell.len()).unwrap();
        writeln!(&mut buf, "self.arena: {}", self.link_alloc.used()).unwrap();
        writeln!(&mut buf, "batch: {}", self.event_batch.len()).unwrap();

        buf
    }

    pub fn handle_event(&mut self, event: &Event, seq: Sequence, _end_of_batch: bool) {
        self.seq = seq;
        match event {
            // in events
            Event::Place(place) => {
                self.place(seq, place.price, place.quantity, place.side, Quantity::ZERO)
            }
            Event::Update(update) => self.update(update.id, update.price, update.quantity),
            Event::Delete(delete) => self.delete(delete.id),
            // out events
            Event::Deal(_) => unreachable!(),
            Event::ExecutionReport(_) => unreachable!(),
        }
    }

    pub fn update(
        &mut self,
        old_id: OrderId,
        new_price: Option<Price>,
        new_quantity: Option<Quantity>,
    ) {
        let Some(mut order_ref) = self.book.order_id.get(old_id) else {
            return;
        };

        // if just reducing quantity
        if new_price.is_none() && new_quantity.is_some_and(|q| q < order_ref.quantity) {
            let reduction = order_ref.quantity - new_quantity.unwrap();
            // Reduce order qty
            order_ref.quantity = new_quantity.unwrap();
            // Reduce level aggregated qty
            order_ref.level.quantity = order_ref.level.quantity - reduction;
            // Publish update
            let execution_report = order_ref.into_execution_report();
            self.out.publish(move |e| *e = execution_report);
            return;
        }

        let side = order_ref.level.side;
        let quantity = new_quantity.unwrap_or(order_ref.quantity) - order_ref.filled;
        let price = new_price.unwrap_or(order_ref.level.price);
        let filled = order_ref.filled;

        self.delete(old_id);
        self.place(old_id, price, quantity, side, filled);
    }

    pub fn place(
        &mut self,
        id: OrderId,
        price: Price,
        quantity: Quantity,
        side: Side,
        filled: Quantity,
    ) {
        let mut quantity = quantity;
        let price = price;

        while let Some(mut matched_level) = self.book.match_level(price, side) {
            if quantity == Quantity::ZERO {
                return;
            }

            quantity = self.match_order(quantity, price, id, &mut matched_level);

            if matched_level.is_empty() {
                self.book.reclaim_level(matched_level);
            }
        }

        if quantity == Quantity::ZERO {
            return;
        }

        let mut level = self.book.get_level(price, side);

        let mut order_ref = self.book.new_order();
        order_ref.init(id, level, quantity, filled);

        self.book.order_id.insert(id, order_ref);

        level.add(order_ref, &mut self.link_alloc);
        level.quantity = quantity + level.quantity;

        let execution_report = order_ref.into_execution_report();

        self.out.publish(|e| *e = execution_report);
    }

    pub fn delete(&mut self, id: OrderId) {
        let Some(order_ref) = self.book.order_id.remove(id) else {
            return;
        };

        let mut level = order_ref.level;

        level.remove(order_ref, &mut self.link_alloc);
        let execution_report = order_ref.into_delete_execution_report();
        self.out.publish(move |e| *e = execution_report);

        // do some GC
        self.book.reclaim_order(order_ref);
        if level.is_empty() {
            self.book.reclaim_level(level);
        }
    }

    fn match_order(
        &mut self,
        aggressor_quantity: Quantity,
        aggressor_price: Price,
        aggressor_id: OrderId,
        level: &mut Level,
    ) -> Quantity {
        if aggressor_quantity == Quantity::ZERO {
            return aggressor_quantity;
        }

        let mut remainder = aggressor_quantity;

        while !level.is_empty() && remainder > Quantity::ZERO {
            let mut order = level.front();

            let trade_quantity;

            if order.quantity <= remainder {
                trade_quantity = order.quantity;

                order.fill(trade_quantity);
                self.event_batch.insert(order.into_execution_report());

                self.event_batch
                    .insert(Event::ExecutionReport(ExecutionReport {
                        id: aggressor_id,
                        parent_id: None,
                        price: aggressor_price,
                        quantity: Quantity(remainder.0 - trade_quantity.0),
                        side: level.side.invert(),
                        total_quantity: aggressor_quantity,
                        filled: aggressor_quantity - remainder,
                        deleted: false,
                    }));

                let (buy_id, sell_id) = match level.side {
                    crate::event::Side::Buy => (order.id, aggressor_id),
                    crate::event::Side::Sell => (aggressor_id, order.id),
                };

                // Clean up fully filled order
                level.remove(order, &mut self.link_alloc);
                self.book.order_id.remove(order.id);
                self.event_batch
                    .insert(order.into_delete_execution_report());
                self.book.reclaim_order(order);
                // Clean

                // Push deal
                self.event_batch.insert(Event::Deal(Deal {
                    buy: buy_id,
                    sell: sell_id,
                    price: level.price,
                    quantity: trade_quantity,
                }));
            } else {
                trade_quantity = remainder;

                level.non_order_remove_fill(trade_quantity);
                order.fill(trade_quantity);

                self.event_batch.insert(order.into_execution_report());

                // Push order update
                self.event_batch
                    .insert(Event::ExecutionReport(ExecutionReport {
                        id: aggressor_id,
                        parent_id: None,
                        price: aggressor_price,
                        quantity: Quantity::ZERO,
                        side: level.side.invert(),
                        total_quantity: aggressor_quantity,
                        filled: aggressor_quantity,
                        deleted: true,
                    }));

                let (buy_id, sell_id) = match level.side {
                    crate::event::Side::Buy => (order.id, aggressor_id),
                    crate::event::Side::Sell => (aggressor_id, order.id),
                };

                // Push deal
                self.event_batch.insert(Event::Deal(Deal {
                    buy: buy_id,
                    sell: sell_id,
                    price: level.price,
                    quantity: trade_quantity,
                }));
            }

            remainder = remainder - trade_quantity;

            self.deals += 1;
        }

        self.out.batch_publish(self.event_batch.len(), |iter| {
            for (idx, e) in iter.enumerate() {
                *e = self.event_batch.get(idx)
            }
        });

        self.event_batch.reset();

        remainder
    }
}

// fn print<OA, LA>(book: &Book<OA, LA>) {
//     let buys: Vec<_> = book.buy.iter().collect();
//     let sells: Vec<_> = book.sell.iter().collect();

//     let mut table = vec![];

//     for i in 0..buys.len().max(sells.len()) {
//         let buy_level = buys.get(i); //.map(|x| unsafe { x.as_ref() });
//         let sell_level = sells.get(i); //.map(|x| unsafe { x.as_ref() });

//         if buy_level.is_none_or(|b| b.is_empty()) && sell_level.is_none_or(|b| b.is_empty()) {
//             continue;
//         }

//         table.push(vec![
//             buy_level
//                 .map(|&x| x.to_string().cell())
//                 .unwrap_or("".cell()),
//             sell_level
//                 .map(|x| x.to_string().cell())
//                 .unwrap_or("".cell()),
//         ]);

//         let order_len = buy_level
//             .map(|b| b.orders.len())
//             .unwrap_or_default()
//             .max(sell_level.map(|b| b.orders.len()).unwrap_or_default());

//         for i in 0..order_len {
//             let buy = buy_level.map(|b| b.orders.get(i)).flatten();
//             let sell = sell_level.map(|b| b.orders.get(i)).flatten();

//             table.push(vec![
//                 buy.map(|x| x.to_string().cell())
//                     .unwrap_or("".cell())
//                     .justify(cli_table::format::Justify::Right),
//                 sell.map(|x| x.to_string().cell())
//                     .unwrap_or("".cell())
//                     .justify(cli_table::format::Justify::Right),
//             ]);
//         }
//     }

//     let table = table
//         .table()
//         .title(vec!["Buys".cell().bold(true), "Sells".cell().bold(true)])
//         .bold(true);

//     cli_table::print_stdout(table).unwrap();
// }

#[cfg(test)]
mod tests {
    use super::*;

    fn make_outgoing() -> SingleProducer<Event, SingleConsumerBarrier> {
        disruptor::build_single_producer(
            2048,
            || Event::Delete(crate::event::Delete { id: 0 }),
            disruptor::BusySpinWithSpinLoopHint,
        )
        .handle_events_with(|_, _, _| ())
        .build()
    }

    #[test]
    fn test() {
        let mut idx = 1;

        let mut me = MatchingEngine::new(make_outgoing());

        me.place(idx, Price(100), Quantity(100), Side::Buy, Quantity(0));

        idx += 1;

        me.place(idx, Price(110), Quantity(100), Side::Sell, Quantity(0));
        me.update(idx, None, Some(Quantity(50)));
        me.update(idx, Some(Price(150)), None);
        me.update(idx, None, Some(Quantity(150)));
        me.update(idx, Some(Price(70)), None);
        me.delete(idx);

        assert_eq!(me.deals, 1);
        assert_eq!(me.book.order_id.is_empty(), true);
    }

    #[test]
    fn two_orders_at_same_level_are_both_matched() {
        let mut me = MatchingEngine::new(make_outgoing());

        // Two buy orders resting at the same price.
        me.place(1, Price(100), Quantity(50), Side::Buy, Quantity(0));
        me.place(2, Price(100), Quantity(50), Side::Buy, Quantity(0));

        // A sell that crosses the full combined quantity — should produce 2 deals.
        me.place(3, Price(100), Quantity(100), Side::Sell, Quantity(0));

        assert_eq!(me.deals, 2, "both buy orders should have been matched");
        assert!(
            me.book.order_id.is_empty(),
            "no open orders should remain after full fill"
        );
    }

    #[test]
    fn price_time_priority_best_ask_matched_first() {
        let mut me = MatchingEngine::new(make_outgoing());

        me.place(1, Price(100), Quantity(50), Side::Sell, Quantity(0));
        me.place(2, Price(90), Quantity(50), Side::Sell, Quantity(0));

        // Buy that can fill exactly one level — must match at 90 (best ask).
        me.place(3, Price(110), Quantity(50), Side::Buy, Quantity(0));

        // sell@90 should have been consumed; sell@100 should remain.
        assert_eq!(me.book.sell.len(), 1, "one sell level should remain");
        assert_eq!(
            me.book.sell[0].price,
            Price(100),
            "sell@90 (best ask) should have been consumed first, leaving sell@100"
        );
    }

    #[test]
    fn price_time_priority_best_bid_matched_first() {
        let mut me = MatchingEngine::new(make_outgoing());

        me.place(1, Price(110), Quantity(50), Side::Buy, Quantity(0));
        me.place(2, Price(100), Quantity(50), Side::Buy, Quantity(0));

        // Sell that can fill exactly one level — must match at 110 (best bid).
        me.place(3, Price(90), Quantity(50), Side::Sell, Quantity(0));

        // buy@110 should have been consumed; buy@100 should remain.
        assert_eq!(me.book.buy.len(), 1, "one buy level should remain");
        assert_eq!(
            me.book.buy[0].price,
            Price(100),
            "buy@110 (best ask) should have been consumed first, leaving buy@100"
        );
    }
}
