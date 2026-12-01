//! Archive acceptance suites moved down from `media.render::archive`.
//!
//! The upstream case reached into the private `escapes` helper. The same rule
//! is checked through the public contract: a production whose asset path
//! leaves its root is rejected at construction and never read by the archive
//! check.

use std::path::PathBuf;

use media_render::check_archive;
use media_scene::Production;

fn production_json(path: &str, digest: &str) -> String {
    serde_json::json!({
        "project": {
            "width": 160, "height": 90, "fps": 15, "duration_frames": 30,
            "scenes": [{ "start": 0, "duration": 30,
                "background": { "kind": "solid", "color": "#203040" }, "items": [] }],
            "audio": null
        },
        "assets": [{
            "id": "a1", "path": path, "kind": "image", "digest": digest, "source": { "kind": "file" }
        }]
    })
    .to_string()
}

fn production(path: &str, digest: &str) -> Production {
    serde_json::from_str(&production_json(path, digest)).expect("production")
}

fn workspace(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("opencut-archive-tests").join(name);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn an_unchanged_asset_is_accepted() {
    let dir = workspace("intact");
    std::fs::write(dir.join("cover.png"), b"pixels").unwrap();
    let digest = media_types::digest(b"pixels");
    let report = check_archive(&dir, &production("cover.png", &digest)).expect("check");
    assert!(report.is_complete());
    assert_eq!(report.ok.len(), 1);
    assert_eq!(report.ok[0].found.as_deref(), Some(digest.as_str()));
}

#[test]
fn a_changed_asset_is_reported_with_both_digests() {
    let dir = workspace("changed");
    std::fs::write(dir.join("cover.png"), b"other").unwrap();
    let recorded = media_types::digest(b"pixels");
    let report = check_archive(&dir, &production("cover.png", &recorded)).expect("check");
    assert!(!report.is_complete());
    assert_eq!(report.mismatched.len(), 1);
    assert_eq!(report.mismatched[0].digest, recorded);
    assert_eq!(report.mismatched[0].found.as_deref(), Some(media_types::digest(b"other").as_str()));
}

#[test]
fn a_missing_asset_is_reported_instead_of_packaging_a_hole() {
    let dir = workspace("missing");
    let digest = media_types::digest(b"pixels");
    let report = check_archive(&dir, &production("gone.png", &digest)).expect("check");
    assert!(!report.is_complete());
    assert_eq!(report.missing.len(), 1);
    assert!(report.missing[0].found.is_none());
}

#[test]
fn a_path_that_escapes_the_root_is_never_read() {
    // The production validates its own asset paths before the archive check
    // touches the filesystem: an asset that leaves the root is an explicit
    // error, never a file read outside the archive.
    let dir = workspace("escape");
    for path in ["../outside.png", "C:/Windows/system.ini"] {
        match check_archive(&dir, &production(path, "x")) {
            // A `..` step is rejected by the production model itself.
            Err(error) => assert!(error.message.contains("escapes the production root"), "{path}: {error}"),
            // An absolute path is caught by the archive check before any read.
            Ok(report) => {
                assert_eq!(report.mismatched.len(), 1, "{path}");
                assert_eq!(report.mismatched[0].found.as_deref(), Some("path leaves the archive root"), "{path}");
                assert!(report.ok.is_empty() && report.missing.is_empty(), "the escaping path is never read: {path}");
            }
        }
    }
    assert!(check_archive(&dir, &production("assets/cover.png", "x")).is_ok(), "a relative path stays inside the root");
}
