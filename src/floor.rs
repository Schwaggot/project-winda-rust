#[derive(Copy, Clone, Debug, PartialEq)]
pub(crate) struct Floor {
    pub(crate) number: i8,
    pub(crate) width: f32,
    pub(crate) height: f32,
    pub(crate) building_height: f32,
    pub(crate) elevator_shaft_width: f32,
    pub(crate) altitude: f32,
}

impl Floor {
    pub(crate) fn new() -> Floor {
        Floor {
            number: 0,
            width: 0.0,
            height: 3.0,
            building_height: 0.0,
            elevator_shaft_width: 3.0,
            altitude: 0.0,
        }
    }
}
