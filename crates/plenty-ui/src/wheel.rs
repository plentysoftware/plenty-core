//! The bedtime and wake-up wheel's rules (Plenty Core 0.34.0, plan 2.7; Clock's sleep wheel, written once). The
//! Slint piece is `Wheel`; these are its rules once more in Rust, so they're tested (the Slint copies them).
//!
//! The face is 12 hours round. A time is minutes of the day (0 to 1439); a finger at an angle means one of two times
//! (am or pm), and the wheel takes the one nearer where that end was, so a handle never jumps half a day.
//!
//! ```
//! use plenty_ui::wheel::{degrees, minutes_near, moved_both};
//! assert_eq!(degrees(22 * 60), 300.0);
//! assert_eq!(minutes_near(300.0, 21 * 60, 15), 22 * 60);
//! assert_eq!(moved_both((22 * 60, 6 * 60), 30), (22 * 60 + 30, 6 * 60 + 30));
//! ```

/// Minutes in a day.
pub const DAY: i32 = 1440;
/// Minutes once round the face.
pub const FACE: i32 = 720;

/// Where a time sits on the face: degrees clockwise from 12.
pub fn degrees(minutes: i32) -> f32 {
    minutes.rem_euclid(FACE) as f32 / FACE as f32 * 360.0
}

/// The time at `degrees` on the face (any angle, negative too), in `step`s, in the half of the day nearer `near`.
pub fn minutes_near(degrees: f32, near: i32, step: i32) -> i32 {
    let step = step.max(1);
    let raw = (degrees.rem_euclid(360.0) / 360.0 * FACE as f32 / step as f32).round() as i32 * step;
    let m = raw.rem_euclid(FACE);
    let apart = |t: i32| {
        let d = (t - near).rem_euclid(DAY);
        d.min(DAY - d)
    };
    if apart(m) <= apart(m + FACE) {
        m
    } else {
        m + FACE
    }
}

/// Both ends moved by `by` minutes (the arc dragged), wrapping round the day.
pub fn moved_both((start, end): (i32, i32), by: i32) -> (i32, i32) {
    ((start + by).rem_euclid(DAY), (end + by).rem_euclid(DAY))
}

/// How far round the face a finger went from `from` to `to` (both minutes), the short way: -360 to 359.
pub fn turned(from: i32, to: i32) -> i32 {
    (to.rem_euclid(FACE) - from.rem_euclid(FACE) + FACE + FACE / 2).rem_euclid(FACE) - FACE / 2
}

/// How long from `start` to `end`, going forward (overnight included).
pub fn length(start: i32, end: i32) -> i32 {
    (end - start).rem_euclid(DAY)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_sit_round_a_12_hour_face() {
        assert_eq!(degrees(0), 0.0);
        assert_eq!(degrees(3 * 60), 90.0);
        assert_eq!(degrees(15 * 60), 90.0, "3 pm is where 3 am is");
        assert_eq!(degrees(9 * 60 + 30), 285.0);
    }

    #[test]
    fn a_handle_never_jumps_half_a_day() {
        // bedtime 10:45 pm dragged to 11 on the face stays at night
        assert_eq!(minutes_near(330.0, 22 * 60 + 45, 15), 23 * 60);
        // the alarm 6:30 am dragged to 7 stays in the morning
        assert_eq!(minutes_near(210.0, 6 * 60 + 30, 15), 7 * 60);
        // past midnight: 11:45 pm dragged to 12:15 goes to 12:15 am, not pm
        assert_eq!(minutes_near(7.5, 23 * 60 + 45, 15), 15);
        // atan2's negative angles
        assert_eq!(minutes_near(-90.0, 21 * 60, 15), 21 * 60);
    }

    #[test]
    fn times_move_in_steps() {
        assert_eq!(minutes_near(31.0, 60, 15), 60);
        assert_eq!(minutes_near(32.0, 60, 5), 65);
        assert_eq!(minutes_near(31.0, 60, 0), 62, "a step of 0 is a step of 1");
    }

    #[test]
    fn dragging_the_arc_moves_both_ends_round_the_day() {
        assert_eq!(moved_both((23 * 60 + 30, 7 * 60), 60), (30, 8 * 60));
        assert_eq!(moved_both((15, 7 * 60), -30), (DAY - 15, 6 * 60 + 30));
        assert_eq!(length(22 * 60, 6 * 60), 8 * 60);
        assert_eq!(length(6 * 60, 22 * 60), 16 * 60);
    }

    #[test]
    fn a_turn_is_the_short_way_round() {
        assert_eq!(turned(0, 30), 30);
        assert_eq!(turned(30, 0), -30);
        assert_eq!(turned(700, 10), 30, "past 12 on the face");
        assert_eq!(turned(10, 700), -30);
        assert_eq!(
            turned(22 * 60, 10 * 60 + 15),
            15,
            "am and pm are one place on the face"
        );
    }
}
