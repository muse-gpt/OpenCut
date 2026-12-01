//! Migrated from boost.rs `projects/media/media.motion/src/id.rs` at `fc1619cb3a04`.
//! Owner: OpenCut. Upstream keeps production code and public contracts only.
//! This file is the authoritative detailed regression for that unit.

use media_motion::*;


    #[test]
    fn rejects_empty_and_whitespace_ids() {
        assert!(NodeId::new("").is_err());
        assert!(NodeId::new("left panel").is_err());
        assert_eq!(NodeId::new("left-panel").unwrap().as_str(), "left-panel");
    }
