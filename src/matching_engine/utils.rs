use crate::event::Event;

pub(super) trait IntoEvent {
    fn into_event(&self) -> Event;
}

pub(super) trait IntoEventWith<S> {
    fn into_event(&self, state: &S) -> Event;
}
