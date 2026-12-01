//! Migrated from boost.rs `projects/media/media.types/src/digest.rs` at `fc1619cb3a04`.
//! Owner: OpenCut. Upstream keeps production code and public contracts only.
//! This file is the authoritative detailed regression for that unit.

use media_types::*;


    use media_types::digest;

    /// Fixed vectors keep the format stable: a stored digest must still
    /// compare after the algorithm is touched.
    #[test]
    fn known_values_are_stable() {
        assert_eq!(digest(b""), "cbf29ce484222325");
        assert_eq!(digest(b"a"), "af63dc4c8601ec8c");
        assert_eq!(digest(b"foobar"), "85944171f73967e8");
    }

    #[test]
    fn one_changed_byte_changes_the_digest() {
        assert_ne!(digest(b"frame-001"), digest(b"frame-002"));
    }
