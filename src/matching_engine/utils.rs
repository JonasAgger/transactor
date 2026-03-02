use std::mem::ManuallyDrop;

use crate::event::Event;

pub(super) trait IntoEvent {
    fn into_event(&self) -> Event;
}

pub(super) trait IntoEventWith<S> {
    fn into_event(&self, state: &S) -> Event;
}

pub struct EventBatch {
    event_batch: Box<[ManuallyDrop<Event>; 256]>,
    idx: usize,
}

impl EventBatch {
    pub fn new() -> Self {
        Self {
            event_batch: unsafe { Box::new_zeroed().assume_init() },
            idx: 0,
        }
    }

    #[inline]
    pub fn reset(&mut self) {
        self.idx = 0;
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.idx
    }

    #[inline]
    pub fn insert(&mut self, event: Event) {
        self.event_batch[self.idx] = ManuallyDrop::new(event);
        self.idx += 1;
    }

    #[inline]
    pub fn get(&mut self, idx: usize) -> Event {
        ManuallyDrop::into_inner(self.event_batch[idx])
    }
}
