use std::fmt::Display;

use crate::{
    alloc::Handle,
    event::{Event, ExecutionReport},
    types::{OrderId, Quantity},
};

use super::level::LevelRef;

pub type OrderRef = Handle<Order>;

pub struct Order {
    pub id: OrderId,
    // pub parent_id: Option<OrderId>, // Just keep initial id.
    pub level: LevelRef,
    pub quantity: Quantity,
    pub filled: Quantity,
}

impl Order {
    pub fn init(&mut self, id: OrderId, level: LevelRef, quantity: Quantity, filled: Quantity) {
        self.id = id;
        self.level = level;
        self.quantity = quantity;
        self.filled = filled;
    }

    pub fn into_execution_report(&self) -> Event {
        Event::ExecutionReport(ExecutionReport {
            id: self.id,
            parent_id: None,
            price: self.level.price,
            quantity: self.quantity,
            filled: self.filled,
            side: self.level.side,
            total_quantity: self.quantity + self.filled,
            deleted: false,
        })
    }

    pub fn into_delete_execution_report(&self) -> Event {
        Event::ExecutionReport(ExecutionReport {
            id: self.id,
            parent_id: None,
            price: self.level.price,
            quantity: self.quantity,
            filled: self.filled,
            side: self.level.side,
            total_quantity: self.quantity + self.filled,
            deleted: true,
        })
    }

    pub fn fill(&mut self, qty: Quantity) {
        self.quantity = self.quantity - qty;
        self.filled = self.filled + qty;
    }

    pub fn is_filled(&self) -> bool {
        self.quantity == Quantity::ZERO
    }
}

impl Display for Order {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Order: Qty: {}, Fill: {}",
            self.quantity.0, self.filled.0
        )
    }
}

impl PartialEq for Order {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
