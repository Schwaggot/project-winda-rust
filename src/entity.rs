use std::time::Duration;

pub(crate) trait Entity: Sized {
    fn simulate(&mut self, time: Duration);
}
