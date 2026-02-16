use std::{collections::VecDeque, fmt::Display, ops::Deref, ptr::NonNull};

use crate::{
    alloc::Handle,
    event::Side,
    types::{Price, Quantity},
};

use super::order::OrderRef;

pub type LevelRef = Handle<Level>;

#[derive(PartialEq, Eq)]
pub struct Level {
    pub side: Side,
    pub price: Price,
    pub quantity: Quantity,
    pub orders: VecDeque<OrderRef>,
}

impl Level {
    pub fn remove(&mut self, order_ref: OrderRef) {
        let Some(idx) = self.orders.iter().position(|&x| x == order_ref) else {
            return;
        };

        if idx == (self.orders.len() - 1) {
            self.orders.pop_back();
        } else if idx == 0 {
            self.orders.pop_front();
        } else {
            self.orders.remove(idx);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.orders.is_empty()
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
