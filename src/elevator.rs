use std::time::Duration;

use crate::elevator_shaft::ElevatorShaft;
use crate::entity::Entity;

#[derive(Copy, Clone, Debug, PartialEq)]
pub(crate) enum State {
    Stopped,
    Accelerating,
    Decelerating,
    MaxVelocity,
    Overweight,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub(crate) enum DoorState {
    Closed,
    Closing,
    Open,
    Opening,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub(crate) enum Direction {
    Up,
    Down,
}

#[derive(Debug)]
pub(crate) struct Elevator {
    // width in meters
    width: f32,
    // height in meters
    height: f32,

    // maximum weight in kg
    max_weight: f32,
    // maximum capacity
    max_passengers: u8,
    // maximum velocity in m/s
    max_velocity: f32,
    // in meters
    min_altitude: f32,
    // maximum altitude in meters
    max_altitude: f32,
    // time the doors stay open
    door_remain_open_duration: Duration,
    // time it takes to open/close the doors
    door_action_duration: Duration,
    // acceleration in m/s²
    pub(crate) acceleration: f32,
    // deceleration in m/s²
    pub(crate) deceleration: f32,

    // altitude in meters
    pub(crate) altitude: f32,
    // target altitude in meters
    pub(crate) target_altitude: f32,
    // weight in kg
    pub(crate) weight: f32,
    // current number of people inside
    passengers: u8,
    // velocity in m/s
    pub(crate) velocity: f32,

    pub(crate) door_state: DoorState,
    door_action_time_elapsed: Duration,
    state: State,
    pub(crate) direction: Direction,
}

impl Elevator {
    pub(crate) fn new() -> Self {
        Self {
            width: 2.8,
            height: 2.2,

            max_weight: 250.0,
            max_passengers: 6,
            max_velocity: 1.6,
            min_altitude: 0.0,
            max_altitude: 64.0,
            door_remain_open_duration: Duration::from_secs(10),
            door_action_duration: Duration::from_millis(2500),
            acceleration: 0.6,
            deceleration: 0.7,

            altitude: 0.0,
            target_altitude: 32.0,
            weight: 0.0,
            passengers: 0,
            velocity: 0.0,

            door_state: DoorState::Open,
            door_action_time_elapsed: Duration::from_millis(0),
            state: crate::elevator::State::Stopped,
            direction: crate::elevator::Direction::Up,
        }
    }
}

impl Entity for Elevator {
    fn simulate(&mut self, time_delta: Duration) {
        if self.altitude != self.target_altitude {
            // update door state
            if self.door_state != DoorState::Closed {
                self.door_state = match self.door_state {
                    DoorState::Open => DoorState::Closing,
                    DoorState::Closing => DoorState::Closed,
                    DoorState::Opening => DoorState::Open,
                    _ => self.door_state,
                };
                return;
            }

            assert_eq!(self.door_state, DoorState::Closed);

            // update velocity
            if self.velocity < self.max_velocity {
                self.velocity = self.velocity + self.acceleration * time_delta.as_secs_f32();
                if self.velocity > self.max_velocity {
                    self.velocity = self.max_velocity
                }
            }

            // update altitude
            // if self.altitude > 3.6 {
            // println!("{:.3} + {:.3} * {:.9}", self.altitude, self.velocity, time_delta.as_secs_f32());
            // }
            self.altitude = self.altitude + self.velocity * time_delta.as_secs_f32();
            if self.altitude > self.max_altitude {
                self.altitude = self.max_altitude;
            }
        }
    }
}

impl std::fmt::Display for Elevator {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Elevator alt={:4.2}m target_alt={:4.2}m direction={:?} v={:5.3}m/s a={:1.1}m/s² doors={:?} state={:?}", self.altitude, self.target_altitude, self.direction, self.velocity, self.acceleration, self.door_state, self.state)
    }
}
