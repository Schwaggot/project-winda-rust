use crate::elevator::Elevator;

#[derive(Debug)]
pub(crate) struct Building {
    pub(crate) width: f32,
    pub(crate) height: f32,
    pub(crate) altitude: f32,
    pub(crate) elevator: Elevator,
}

impl Building {
    pub fn new() -> Self {
        Self {
            width: 32.0,
            height: 63.0,
            altitude: 0.0,
            elevator: Elevator::new(),
        }
    }
}
