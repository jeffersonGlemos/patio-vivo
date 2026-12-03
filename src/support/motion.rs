//! Where an actor is along its route at a given moment. The database only stores the plan; this
//! pure function (mirrored in `resources/js/lib/waretrack/motion.ts`) derives the live state, so
//! the server at 1 Hz and the browser at 60 fps always agree.

use serde::{Deserialize, Serialize};

use crate::support::lang::Text;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Route {
    /// Polyline on the floor plan, in metres.
    pub path: Vec<[f64; 2]>,
    #[serde(default)]
    pub stops: Vec<Stop>,
    /// Distance ranges driven in reverse, such as a truck backing into a dock bay.
    #[serde(default)]
    pub reversed: Vec<[f64; 2]>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stop {
    /// Distance along the path where the actor halts.
    pub distance: f64,
    pub dwell_s: f64,
    pub label: Text,
    /// The network node the stop is at, such as `D-02-BAY`.
    #[serde(default)]
    pub node: Option<String>,
    /// A pallet picked up or set down here, so a forklift's load follows its stops.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub load: Option<Load>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Load {
    PickUp,
    DropOff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Pending,
    Moving,
    Dwelling,
    Arrived,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Motion {
    pub x: f64,
    pub y: f64,
    /// Yaw on the floor plan: 0 faces +y, which is the scene's +z.
    pub heading: f64,
    pub distance: f64,
    pub phase: Phase,
    /// The stop being served, or the next one while moving.
    pub stop: Option<usize>,
    pub progress: f64,
    pub remaining_s: f64,
}

impl Route {
    pub fn length(&self) -> f64 {
        self.path.windows(2).map(|pair| segment_length(pair[0], pair[1])).sum()
    }

    pub fn duration(&self, speed: f64) -> f64 {
        self.length() / speed + self.stops.iter().map(|stop| stop.dwell_s).sum::<f64>()
    }

    /// When the actor reaches a stop and when it leaves it, in seconds of mission time.
    pub fn stop_window(&self, speed: f64, index: usize) -> Option<(f64, f64)> {
        let mut clock = 0.0;
        let mut travelled = 0.0;

        for (at, stop) in self.stops.iter().enumerate() {
            clock += (stop.distance - travelled) / speed;
            travelled = stop.distance;
            if at == index {
                return Some((clock, clock + stop.dwell_s));
            }
            clock += stop.dwell_s;
        }

        None
    }

    pub fn state_at(&self, speed: f64, elapsed_s: f64) -> Motion {
        let total = self.duration(speed);
        let length = self.length();

        if elapsed_s < 0.0 {
            return self.motion(0.0, Phase::Pending, (!self.stops.is_empty()).then_some(0), 0.0, total);
        }

        let mut clock = 0.0;
        let mut travelled = 0.0;

        for (index, stop) in self.stops.iter().enumerate() {
            let drive = (stop.distance - travelled) / speed;
            if elapsed_s < clock + drive {
                let distance = travelled + (elapsed_s - clock) * speed;
                return self.motion(
                    distance,
                    Phase::Moving,
                    Some(index),
                    elapsed_s / total,
                    total - elapsed_s,
                );
            }
            clock += drive;
            travelled = stop.distance;

            if elapsed_s < clock + stop.dwell_s {
                return self.motion(
                    travelled,
                    Phase::Dwelling,
                    Some(index),
                    elapsed_s / total,
                    total - elapsed_s,
                );
            }
            clock += stop.dwell_s;
        }

        let drive = (length - travelled) / speed;
        if elapsed_s < clock + drive {
            let distance = travelled + (elapsed_s - clock) * speed;
            return self.motion(distance, Phase::Moving, None, elapsed_s / total, total - elapsed_s);
        }

        self.motion(length, Phase::Arrived, None, 1.0, 0.0)
    }

    fn motion(&self, distance: f64, phase: Phase, stop: Option<usize>, progress: f64, remaining_s: f64) -> Motion {
        let (x, y, heading) = self.point_at(distance);
        let reversed = self
            .reversed
            .iter()
            .any(|[from, to]| distance > *from && distance <= *to);
        let heading = if reversed {
            normalize(heading + std::f64::consts::PI)
        } else {
            heading
        };

        Motion {
            x,
            y,
            heading,
            distance,
            phase,
            stop,
            progress: progress.clamp(0.0, 1.0),
            remaining_s: remaining_s.max(0.0),
        }
    }

    /// The point at a distance along the path and the heading of the segment it lies on. At a
    /// vertex it keeps the incoming segment's heading, so an actor halted at a stop doesn't snap
    /// to face its next leg...
    fn point_at(&self, distance: f64) -> (f64, f64, f64) {
        let mut walked = 0.0;
        let mut heading = 0.0;

        for pair in self.path.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let length = segment_length(a, b);
            if length == 0.0 {
                continue;
            }
            heading = (b[0] - a[0]).atan2(b[1] - a[1]);

            if distance <= walked + length {
                let t = (distance - walked) / length;
                return (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, heading);
            }
            walked += length;
        }

        let last = self.path.last().copied().unwrap_or([0.0, 0.0]);
        (last[0], last[1], heading)
    }
}

fn segment_length(a: [f64; 2], b: [f64; 2]) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

fn normalize(angle: f64) -> f64 {
    let turn = std::f64::consts::TAU;
    let wrapped = angle.rem_euclid(turn);
    if wrapped > std::f64::consts::PI {
        wrapped - turn
    } else {
        wrapped
    }
}
