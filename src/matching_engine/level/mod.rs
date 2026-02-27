mod order_list;

use std::fmt::Display;

use crate::{
    alloc::{Handle, arena_pool::ArenaPool},
    event::Side,
    matching_engine::level::order_list::OrderList,
    types::{Price, Quantity},
};

pub use order_list::Link;

use super::order::OrderRef;

pub type LevelRef = Handle<Level>;

pub struct Level {
    pub side: Side,
    pub price: Price,
    pub quantity: Quantity,
    orders: OrderList,
}

impl Level {
    pub fn init(&mut self, price: Price, side: Side) {
        self.price = price;
        self.side = side;
        self.quantity = Quantity::ZERO;
        self.orders.init();
    }

    pub fn non_order_remove_fill(&mut self, fill: Quantity) {
        self.quantity = self.quantity - fill;
    }

    pub fn add(&mut self, order: OrderRef, alloc: &mut ArenaPool<Link>) {
        self.orders.add(order, alloc);
    }

    pub fn remove(&mut self, order: OrderRef, alloc: &mut ArenaPool<Link>) {
        if self.orders.remove(order, alloc) {
            self.quantity = self.quantity - order.quantity;
        }
    }

    pub fn is_empty(&self) -> bool {
        self.orders.len() == 0
    }

    pub fn len(&self) -> usize {
        self.orders.len()
    }

    pub fn front(&self) -> OrderRef {
        debug_assert!(self.orders.len() > 0);
        self.orders.head()
    }
}

impl Display for Level {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.price.0, self.orders.len())
    }
}

impl Ord for Level {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        match self.side {
            Side::Sell => self.price.cmp(&other.price),
            Side::Buy => other.price.cmp(&self.price),
        }
    }
}

impl PartialOrd for Level {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Level {
    fn eq(&self, other: &Self) -> bool {
        self.side == other.side && self.price == other.price && self.quantity == other.quantity
    }
}

impl Eq for Level {}
