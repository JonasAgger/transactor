use std::fmt::Display;

use crate::{
    alloc::Handle,
    event::Side,
    types::{Price, Quantity},
};

use super::order::OrderRef;

pub type LevelRef = Handle<Level>;

pub struct Level {
    pub side: Side,
    pub price: Price,
    pub quantity: Quantity,
    pub orders: OrderList,
}

impl Level {
    pub fn init(&mut self, price: Price, side: Side) {
        self.price = price;
        self.side = side;
        self.quantity = Quantity::ZERO;
        self.orders.init();
    }

    pub fn remove(&mut self, order_ref: OrderRef) {
        self.orders.remove(order_ref)
    }

    pub fn is_empty(&self) -> bool {
        self.orders.len() == 0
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
            Side::Buy => self.price.cmp(&other.price),
            Side::Sell => other.price.cmp(&self.price),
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

pub struct OrderList {
    head: Link,
    len: usize,
}

impl OrderList {
    fn init(&mut self) {
        self.len = 0;
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn add(&mut self, order: OrderRef) {
        if self.len == 0 {
            self.head.curr = order;
            self.len = 1;
        } else {
        }
    }

    pub fn remove(&mut self, order: OrderRef) {
        if self.len == 1 && Handle::ptr_eq(&self.head.curr, &order) {
            self.len = 0;
        } else {
            let mut idx = 0;
            compile_error!("fix")
        }
    }
}

struct Link {
    curr: OrderRef,
    next: *const Link,
}
