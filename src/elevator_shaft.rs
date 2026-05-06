use crate::floor::Floor;

#[derive(Debug)]
pub(crate) struct ElevatorShaft {
    // width in meters
    width: f32,
    // height in meters
    height: f32,
}

impl ElevatorShaft {
    pub fn new(height: f32) -> Self {
        Self { width: 3.0, height }
    }
}
