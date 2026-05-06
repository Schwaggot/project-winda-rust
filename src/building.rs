use crate::elevator::Elevator;
use crate::elevator_shaft::ElevatorShaft;
use crate::floor::Floor;

#[derive(Debug)]
pub(crate) struct Building {
    pub(crate) width: f32,
    pub(crate) height: f32,
    pub(crate) altitude: f32,

    pub(crate) floors: Vec<Floor>,
    pub(crate) floor_altitudes: Vec<f32>,
    pub(crate) elevator_shaft: ElevatorShaft,
    pub(crate) elevator: Elevator,
}

impl Building {
    pub fn new() -> Self {
        let height = 63.0;
        Self {
            width: 32.0,
            height,
            altitude: 0.0,
            floors: vec![],
            floor_altitudes: vec![],
            elevator_shaft: ElevatorShaft::new(height),
            elevator: Elevator::new(),
        }
    }
}
