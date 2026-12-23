// Counts how often the tipping bucket of the rain gauge moves
// The gauge is the 3d printed one from https://www.instructables.com/DIY-Arduino-Rain-Gauge/
// A magnet on the bucket switches a magnetic (hall effect) sensor on in one of its two positions
use std::time::{Duration, Instant};

// The third sensor connector (J4) on the circuit board, pin 11 on the Pi
#[cfg(not(feature = "no_pi"))]
pub const PIN: i32 = 17;

// Water needed to move the bucket once, from the instructions. Every print is a bit different, so
// measure it with cargo run -- rain and change it here
pub const ML_PER_TIP: f64 = 2.52;
// The size of the funnel's opening (Imbuto.stl)
const FUNNEL_LENGTH_MM: f64 = 154.0;
const FUNNEL_WIDTH_MM: f64 = 94.0;
const FUNNEL_AREA_MM2: f64 = FUNNEL_LENGTH_MM * FUNNEL_WIDTH_MM;
const MM3_PER_ML: f64 = 1000.0;
// Rain in mm is the volume in mm3 divided by the area. This gives 0.174 mm
pub const MM_PER_TIP: f64 = ML_PER_TIP * MM3_PER_ML / FUNNEL_AREA_MM2;

// The sensor has to stay the same for this long to count, so a bouncing bucket isn't counted twice
const SETTLE_TIME: Duration = Duration::from_millis(100);
// How often to look at the sensor
#[cfg(not(feature = "no_pi"))]
pub const POLL_TIME: Duration = Duration::from_millis(10);
// How long the pin gets to reach its level after it is set up
#[cfg(not(feature = "no_pi"))]
const PIN_SETUP_TIME: Duration = Duration::from_millis(10);

pub struct TipCounter {
    // The sensor's level in the position that the bucket is resting in
    position: i32,
    // When the level became different, None while it is the same as position
    changed_at: Option<Instant>,
}

impl TipCounter {
    // The position the bucket starts in is not a tip
    pub fn new(level: i32) -> TipCounter {
        TipCounter { position: level, changed_at: None }
    }
    // Give this the sensor's level often, it returns true once for every time the bucket moved
    // Both directions count because each side of the bucket was full when it moved
    pub fn tipped(&mut self, level: i32, now: Instant) -> bool {
        if level == self.position {
            self.changed_at = None;
            return false;
        }
        let changed_at = *self.changed_at.get_or_insert(now);
        if now.duration_since(changed_at) < SETTLE_TIME {
            return false;
        }
        self.position = level;
        self.changed_at = None;
        true
    }
}

#[cfg(not(feature = "no_pi"))]
pub fn read_level() -> i32 {
    crate::c::wiring_pi::digital_read(PIN)
}

#[cfg(not(feature = "no_pi"))]
pub fn setup() {
    use crate::c::wiring_pi;
    wiring_pi::setup();
    wiring_pi::pin_mode(PIN, wiring_pi::INPUT);
    // Hall sensors only pull the pin low, so the Pi has to pull it high
    wiring_pi::pull_up(PIN);
    // Let the pin reach its level, or the first reading could look like a tip
    std::thread::sleep(PIN_SETUP_TIME);
}

#[cfg(test)]
mod tests {
    use super::*;

    // Gives the counter one level every 10 ms
    fn count(counter: &mut TipCounter, levels: &[(i32, u64)]) -> usize {
        let start = Instant::now();
        let mut time = 0;
        let mut tips = 0;
        for &(level, ms) in levels {
            for _ in 0..ms / 10 {
                tips += usize::from(counter.tipped(level, start + Duration::from_millis(time)));
                time += 10;
            }
        }
        tips
    }

    #[test]
    fn counts_both_directions() {
        assert_eq!(count(&mut TipCounter::new(1), &[(1, 500), (0, 3000), (1, 3000), (0, 3000)]), 3);
    }

    #[test]
    fn starting_position_is_not_a_tip() {
        assert_eq!(count(&mut TipCounter::new(0), &[(0, 5000)]), 0);
        assert_eq!(count(&mut TipCounter::new(1), &[(1, 5000)]), 0);
    }

    #[test]
    fn bouncing_counts_once() {
        let bouncing = [(1, 500), (0, 30), (1, 20), (0, 50), (1, 10), (0, 2000)];
        assert_eq!(count(&mut TipCounter::new(1), &bouncing), 1);
        // A short glitch isn't a tip at all
        assert_eq!(count(&mut TipCounter::new(1), &[(1, 500), (0, 50), (1, 2000)]), 0);
    }

    #[test]
    fn rain_per_tip_matches_the_instructions() {
        assert!((MM_PER_TIP - 0.173).abs() < 0.002, "{}", MM_PER_TIP);
    }
}
