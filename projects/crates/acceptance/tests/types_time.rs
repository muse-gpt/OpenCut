//! Migrated from boost.rs `projects/media/media.types/src/time.rs` at `fc1619cb3a04`.
//! Owner: OpenCut. Upstream keeps production code and public contracts only.
//! This file is the authoritative detailed regression for that unit.

use media_types::*;


    #[test]
    fn whole_fps_derives_seconds_and_samples() {
        let tb = TimeBase::from_fps(15);
        assert_eq!(tb.fps(), 15.0);
        assert_eq!(tb.to_seconds(30), 2.0);
        assert_eq!(tb.to_samples(5, 44_100), 14_700);
        assert_eq!(tb.to_samples_ceil(30, 44_100), 88_200);
    }

    #[test]
    fn rational_fps_is_exact() {
        let tb = TimeBase::rational(30_000, 1_001).expect("valid");
        assert_eq!(tb.to_samples(30, 44_100), 44_144);
        assert_eq!(tb.to_samples_ceil(30, 44_100), 44_145);
        assert!(TimeBase::rational(0, 1).is_none());
    }
