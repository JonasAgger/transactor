use crate::types::{OrderId, Price, Quantity};

#[derive(Debug, Clone, Copy)]
pub enum Event {
    Place(Place),
    Update(Update),
    Delete(Delete),
    Deal(Deal),
    ExecutionReport(ExecutionReport),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Buy,
    Sell,
}

impl Side {
    pub fn invert(&self) -> Side {
        match self {
            Side::Buy => Side::Sell,
            Side::Sell => Side::Buy,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Place {
    pub price: Price,
    pub quantity: Quantity,
    pub side: Side,
}

#[derive(Debug, Clone, Copy)]
pub struct Update {
    pub id: OrderId,
    pub price: Option<Price>,
    pub quantity: Option<Quantity>,
}

#[derive(Debug, Clone, Copy)]
pub struct Delete {
    pub id: OrderId,
}

#[derive(Debug, Clone, Copy)]
pub struct Deal {
    pub buy: OrderId,
    pub sell: OrderId,
    pub price: Price,
    pub quantity: Quantity,
}

#[derive(Debug, Clone, Copy)]
pub struct ExecutionReport {
    pub id: OrderId,
    pub parent_id: Option<OrderId>,
    pub price: Price,
    pub quantity: Quantity,
    pub filled: Quantity,
    pub side: Side,
    pub total_quantity: Quantity,
    pub deleted: bool,
}
