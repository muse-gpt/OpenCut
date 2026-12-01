//! Migrated from boost.rs `projects/media/media.motion/src/time.rs` at `fc1619cb3a04`.
//! Owner: OpenCut. Upstream keeps production code and public contracts only.
//! This file is the authoritative detailed regression for that unit.

use media_motion::*;


    #[test]
    fn once_stops_at_the_end() {
        let window = TimeWindow::once(10, 5);
        assert_eq!(window.local(9.0), None);
        assert_eq!(window.local(10.0), Some(0.0));
        assert_eq!(window.local(12.5), Some(2.5));
        assert_eq!(window.local(15.0), None);
    }

    #[test]
    fn repeat_wraps_and_pingpong_reverses() {
        let repeat = TimeWindow { start: 0, len: 4, loop_mode: LoopMode::Repeat };
        assert_eq!(repeat.local(6.0), Some(2.0));
        let ping = TimeWindow { start: 0, len: 4, loop_mode: LoopMode::PingPong };
        assert_eq!(ping.local(2.0), Some(2.0));
        assert_eq!(ping.local(6.0), Some(2.0));
        assert_eq!(ping.local(4.0), Some(4.0));
    }

    #[test]
    fn zero_length_is_rejected() {
        let mut problems = Vec::new();
        TimeWindow::once(0, 0).validate("node a", &mut problems);
        assert_eq!(problems.len(), 1);
    }
