mod order_lookup;

use rustc_hash::FxHashMap;

use crate::{
    alloc::TypedAllocator,
    event::Side,
    matching_engine::book::order_lookup::OrderLookup,
    types::{OrderId, Price},
};

use super::{
    level::{Level, LevelRef},
    order::{Order, OrderRef},
};

pub struct Book<OA, LA> {
    order_alloc: OA,
    level_alloc: LA,
    pub(super) order_id: OrderLookup,
    pub(super) buy: Vec<LevelRef>,
    pub(super) sell: Vec<LevelRef>,
}

impl<OA: TypedAllocator<Order>, LA: TypedAllocator<Level>> Book<OA, LA> {
    pub fn new() -> Self {
        Self {
            order_alloc: OA::new(65565),
            level_alloc: LA::new(65565),
            order_id: OrderLookup::new(),
            buy: Vec::with_capacity(64),
            sell: Vec::with_capacity(64),
        }
    }

    pub fn new_order(&mut self) -> OrderRef {
        self.order_alloc.alloc()
    }

    pub fn reclaim_order(&mut self, order_ref: OrderRef) {
        self.order_alloc.dealloc(order_ref);
    }

    pub fn reclaim_level(&mut self, level_ref: LevelRef) {
        match level_ref.side {
            Side::Buy => self.buy.retain(|x| x != &level_ref),
            Side::Sell => self.sell.retain(|x| x != &level_ref),
        }
        self.level_alloc.dealloc(level_ref);
    }

    pub fn match_level(&self, aggressor_price: Price, aggressor_side: Side) -> Option<LevelRef> {
        let levels = match aggressor_side {
            Side::Buy => &self.sell,
            Side::Sell => &self.buy,
        };

        if let Some(level) = levels.iter().find(|&l| {
            // let level = l.as_ref();
            !l.is_empty()
                && match aggressor_side {
                    Side::Buy => l.price <= aggressor_price,
                    Side::Sell => l.price >= aggressor_price,
                }
        }) {
            return Some(*level);
        }

        None
    }

    pub fn get_level(&mut self, price: Price, side: Side) -> LevelRef {
        let levels = match side {
            Side::Buy => &mut self.buy,
            Side::Sell => &mut self.sell,
        };

        if let Some(level) = levels.iter().find(|l| l.price == price) {
            return *level;
        }

        let mut level = self.level_alloc.alloc();
        level.init(price, side);

        levels.push(level);

        levels.sort_by(|x, y| x.cmp(y));

        level
    }
}
