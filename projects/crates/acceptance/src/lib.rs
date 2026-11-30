//! Downstream acceptance suites for the media pipeline.
//!
//! The upstream crates keep only cross-platform smoke coverage here; the
//! codec-dependent render, delivery and storyboard contracts are exercised by
//! this package against the pinned upstream revision, gated to Windows where
//! the platform encoder (Media Foundation) is available.
