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
            max_altitude: 10.0,
            door_remain_open_duration: Duration::from_secs(10),
            door_action_duration: Duration::from_millis(2500),
            acceleration: 0.6,
            deceleration: 0.7,

            altitude: 0.0,
            target_altitude: 10.0,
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
        let dt = time_delta.as_secs_f32();
        let arrived = (self.altitude - self.target_altitude).abs() < 1e-4
            && self.velocity.abs() < 1e-4;

        if arrived {
            self.altitude = self.target_altitude;
            self.velocity = 0.0;
            self.state = State::Stopped;
            self.run_door_cycle_after_arrival(time_delta);
            return;
        }

        // To move, the doors must be fully closed. Drive the door state machine
        // using `door_action_duration` rather than discrete frame ticks.
        if self.door_state != DoorState::Closed {
            self.advance_door_animation(time_delta, DoorState::Closed);
            return;
        }

        // Choose direction from the signed distance to the target.
        let signed_distance = self.target_altitude - self.altitude;
        self.direction = if signed_distance >= 0.0 {
            Direction::Up
        } else {
            Direction::Down
        };
        let abs_distance = signed_distance.abs();

        // Distance the cabin needs in order to brake from current velocity to 0.
        // v_f² = v_i² - 2 * a * d  →  d = v² / (2a)
        let braking_distance = (self.velocity * self.velocity) / (2.0 * self.deceleration);

        if abs_distance <= braking_distance {
            self.velocity = (self.velocity - self.deceleration * dt).max(0.0);
            self.state = State::Decelerating;
        } else if self.velocity < self.max_velocity {
            self.velocity = (self.velocity + self.acceleration * dt).min(self.max_velocity);
            self.state = State::Accelerating;
        } else {
            self.state = State::MaxVelocity;
        }

        // Apply velocity to altitude according to the chosen direction. Clamp on
        // arrival so floating-point drift can't push us past the target.
        let step = self.velocity * dt;
        match self.direction {
            Direction::Up => {
                self.altitude += step;
                if self.altitude >= self.target_altitude {
                    self.altitude = self.target_altitude;
                    self.velocity = 0.0;
                }
            }
            Direction::Down => {
                self.altitude -= step;
                if self.altitude <= self.target_altitude {
                    self.altitude = self.target_altitude;
                    self.velocity = 0.0;
                }
            }
        }

        self.altitude = self.altitude.clamp(self.min_altitude, self.max_altitude);
    }
}

impl Elevator {
    /// Advance an in-progress door animation toward `target` (`Open` or
    /// `Closed`). Time-based rather than per-frame so the duration matches
    /// `door_action_duration`.
    fn advance_door_animation(&mut self, dt: Duration, target: DoorState) {
        // Make sure we're transitioning toward the requested target.
        match (self.door_state, target) {
            (DoorState::Open, DoorState::Closed) => {
                self.door_state = DoorState::Closing;
                self.door_action_time_elapsed = Duration::ZERO;
            }
            (DoorState::Closed, DoorState::Open) => {
                self.door_state = DoorState::Opening;
                self.door_action_time_elapsed = Duration::ZERO;
            }
            _ => {}
        }
        self.door_action_time_elapsed += dt;
        if self.door_action_time_elapsed >= self.door_action_duration {
            self.door_state = target;
            self.door_action_time_elapsed = Duration::ZERO;
        }
    }

    /// At the target floor: open doors, hold them open for
    /// `door_remain_open_duration`, then pick a new target so the demo cycles.
    fn run_door_cycle_after_arrival(&mut self, dt: Duration) {
        match self.door_state {
            DoorState::Closed | DoorState::Opening => {
                self.advance_door_animation(dt, DoorState::Open);
            }
            DoorState::Open => {
                self.door_action_time_elapsed += dt;
                if self.door_action_time_elapsed >= self.door_remain_open_duration {
                    self.door_action_time_elapsed = Duration::ZERO;
                    // Toggle between the two ends of the shaft so the elevator
                    // keeps moving while there's no real call-button logic yet.
                    self.target_altitude = if self.target_altitude > self.min_altitude {
                        self.min_altitude
                    } else {
                        self.max_altitude
                    };
                }
            }
            DoorState::Closing => {
                // Shouldn't happen at arrival, but if it does just finish closing.
                self.advance_door_animation(dt, DoorState::Closed);
            }
        }
    }
}

impl std::fmt::Display for Elevator {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Elevator alt={:4.2}m target_alt={:4.2}m direction={:?} v={:5.3}m/s a={:1.1}m/s² doors={:?} state={:?}", self.altitude, self.target_altitude, self.direction, self.velocity, self.acceleration, self.door_state, self.state)
    }
}
