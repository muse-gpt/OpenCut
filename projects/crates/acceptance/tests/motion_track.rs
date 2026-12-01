//! Migrated from boost.rs `projects/media/media.motion/src/track.rs` at `fc1619cb3a04`.
//! Owner: OpenCut. Upstream keeps production code and public contracts only.
//! This file is the authoritative detailed regression for that unit.

use media_motion::*;


    fn ramp() -> Track<f32> {
        Track::new(vec![Key::linear(0, 0.0), Key::eased(10, 10.0, Ease::Linear), Key::linear(20, 0.0)])
    }

    #[test]
    fn interpolates_between_keys_and_holds_the_ends() {
        let track = ramp();
        assert_eq!(track.at(0.0), Some(0.0));
        assert_eq!(track.at(-5.0), Some(0.0));
        assert_eq!(track.at(5.0), Some(5.0));
        assert_eq!(track.at(15.0), Some(5.0));
        assert_eq!(track.at(25.0), Some(0.0));
        // Sub-frame sampling stays continuous.
        let halfway = track.at(2.5).unwrap();
        assert!((halfway - 2.5).abs() < 1e-6);
    }

    #[test]
    fn an_unclamped_track_only_exists_inside_its_keys() {
        let mut track = ramp();
        track.clamp = false;
        assert_eq!(track.at(-1.0), None);
        assert_eq!(track.at(30.0), None);
        assert_eq!(track.at(10.0), Some(10.0));
    }

    #[test]
    fn unsorted_keys_are_reported() {
        let track = Track::new(vec![Key::linear(10, 1.0), Key::linear(0, 0.0)]);
        assert!(!track.is_sorted());
        assert!(ramp().is_sorted());
    }

    #[test]
    fn vector_values_interpolate_per_component() {
        let track = Track::new(vec![Key::linear(0, [0.0, 10.0]), Key::linear(10, [10.0, 0.0])]);
        assert_eq!(track.at(5.0), Some([5.0, 5.0]));
    }
