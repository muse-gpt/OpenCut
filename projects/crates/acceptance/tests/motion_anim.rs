//! Migrated from boost.rs `projects/media/media.motion/src/anim.rs` at `fc1619cb3a04`.
//! Owner: OpenCut. Upstream keeps production code and public contracts only.
//! This file is the authoritative detailed regression for that unit.

use media_motion::*;


    use media_motion::{Key, Track};

    #[test]
    fn sampling_reads_each_track_at_the_same_frame() {
        let animated = Animated {
            x: Some(Track::new(vec![Key::linear(0, 0.0), Key::linear(10, 1.0)])),
            opacity: Some(Track::new(vec![Key::linear(0, 1.0), Key::linear(10, 0.0)])),
            ..Animated::default()
        };
        let motion = animated.sample(5.0);
        assert!((motion.x.unwrap() - 0.5).abs() < 1e-6);
        assert!((motion.opacity - 0.5).abs() < 1e-6);
        assert_eq!(motion.y, None);
    }

    #[test]
    fn follow_uses_arc_length_not_point_index() {
        // The second segment is nine times longer than the first.
        let follow = Follow { points: vec![[0.0, 0.0], [0.1, 0.0], [1.0, 0.0]], smooth: false, closed: false };
        let quarter = follow.point_at(0.25).unwrap();
        assert!((quarter[0] - 0.25).abs() < 1e-5, "got {quarter:?}");
        assert_eq!(follow.point_at(0.0), Some([0.0, 0.0]));
        assert_eq!(follow.point_at(1.0), Some([1.0, 0.0]));
    }

    #[test]
    fn follow_without_progress_is_reported() {
        let animated =
            Animated { follow: Some(Follow { points: vec![[0.0, 0.0], [1.0, 1.0]], smooth: false, closed: false }), ..Animated::default() };
        let mut problems = Vec::new();
        animated.validate("node a", &mut problems);
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("progress"));
    }
