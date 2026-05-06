use crate::building::Building;
use crate::person::Person;

pub(crate) struct World {
    pub(crate) building: Building,
    pub(crate) persons: Vec<Person>,
}

impl World {
    pub fn new() -> Self {
        Self {
            building: Building::new(),
            persons: Vec::new(),
        }
    }
}
