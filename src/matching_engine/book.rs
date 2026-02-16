use std::collections::{HashMap, VecDeque};

use crate::{
    alloc::TypedAllocator,
    event::Side,
    types::{OrderId, Price, Quantity},
};

use super::{
    level::{Level, LevelRef},
    order::{Order, OrderRef},
};

pub struct Book<OA, LA> {
    order_alloc: OA,
    level_alloc: LA,
    pub(super) order_id: HashMap<OrderId, OrderRef>,
    pub(super) buy: Vec<LevelRef>,
    pub(super) sell: Vec<LevelRef>,
}

impl<OA: TypedAllocator<Order>, LA: TypedAllocator<Level>> Book<OA, LA> {
    pub fn new() -> Self {
        Self {
            order_alloc: OA::new(65565),
            level_alloc: LA::new(65565),
            order_id: HashMap::with_capacity(2048),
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
            !l.orders.is_empty()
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
        level.price = price;
        level.side = side;
        level.quantity = Quantity::ZERO;
        level.orders = VecDeque::with_capacity(16);

        levels.push(level);

        levels.sort_by(|x, y| x.cmp(y));

        level
    }
}
