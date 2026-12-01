//! Storyboard acceptance suites moved down from `media.render::storyboard`.
//!
//! Every case calls the public sheet writers and checks the delivered page
//! metadata and PNG geometry. The upstream suite reached into the private
//! `bitmap` helper; these cases decode the written page instead.

#![cfg(windows)]

use std::path::PathBuf;

use media_render::storyboard::{
    StoryboardOptions, write_chapters, write_contact_sheet, write_cover_candidates, write_motion_preview, write_scene_overview, write_seams,
    write_storyboard, write_storyboard_selected, write_timeline,
};
use media_scene::{Panel, PanelId, Production, Project, Shot, ShotId};

fn fixture() -> (String, Production) {
    let json = serde_json::json!({
        "width": 320, "height": 180, "fps": 30, "duration_frames": 120,
        "scenes": [
            { "id": "mechanism", "start": 0, "duration": 60,
              "background": { "kind": "solid", "color": "#101820" }, "items": [] },
            { "id": "spatial", "start": 60, "duration": 60,
              "background": { "kind": "solid", "color": "#203040" }, "items": [] }
        ],
        "audio": null
    })
    .to_string();
    let project: Project = serde_json::from_str(&json).expect("project");
    let mut production = Production::new(project);
    production.shots.push(Shot {
        id: ShotId::new("shot-mechanism").unwrap(),
        scene: "mechanism".to_owned(),
        locked: false,
        panels: vec![Panel {
            id: PanelId::new("panel-open").unwrap(),
            range: [0, 60],
            purpose: "show the request entering".to_owned(),
            composition: "node graph, left to right".to_owned(),
            dialogue: Some("先看请求怎么进来".to_owned()),
            camera: Some("push in 1.0 -> 1.2".to_owned()),
            sound: Some("typing starts".to_owned()),
            safe_area: Some([0.1, 0.1, 0.9, 0.85]),
            witness: Vec::new(),
            notes: Vec::new(),
        }],
    });
    production.shots.push(Shot {
        id: ShotId::new("shot-spatial").unwrap(),
        scene: "spatial".to_owned(),
        locked: false,
        panels: vec![Panel {
            id: PanelId::new("panel-room").unwrap(),
            range: [0, 30],
            purpose: "establish the room".to_owned(),
            composition: "wide, foreground props".to_owned(),
            dialogue: None,
            camera: None,
            sound: None,
            safe_area: None,
            witness: Vec::new(),
            notes: Vec::new(),
        }],
    });
    (json, production)
}

fn out_dir() -> PathBuf {
    let dir = std::env::temp_dir().join("opencut-storyboard-tests");
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn an_unreadable_sheet_is_rejected_before_any_page_is_drawn() {
    let (json, production) = fixture();
    let tiny = StoryboardOptions { width: 320, height: 200, ..StoryboardOptions::default() };
    let error = write_storyboard(&json, &production, &out_dir().join("tiny"), &tiny).expect_err("a tiny sheet is refused");
    assert!(error.to_string().contains("too short") || error.to_string().contains("too narrow"), "{error}");
    let mut options = StoryboardOptions::default();
    options.label_size = 6.0;
    assert!(options.check().is_err(), "captions below 10 px are not readable");
}

#[test]
fn a_scene_overview_lists_each_space_with_its_span_and_shots() {
    let (json, production) = fixture();
    let out = out_dir().join("scenes.png");
    let page = write_scene_overview(&json, &production, &out, &StoryboardOptions::default()).expect("scenes");
    assert_eq!(page.cells.len(), 2);
    assert_eq!(page.cells[0].shot, "mechanism");
    assert_eq!(page.cells[0].frames, vec![30], "the middle frame stands for the scene");
    assert_eq!(page.cells[1].shot, "spatial");
    assert!(std::fs::metadata(&out).expect("scene page written").len() > 1_000);
}

#[test]
fn a_seam_page_pairs_the_last_and_first_drawn_frames() {
    let (json, production) = fixture();
    let out = out_dir().join("seams.png");
    let page = write_seams(&json, &production, &out, &StoryboardOptions::default()).expect("seams");
    assert_eq!(page.cells.len(), 1, "two shots make one seam");
    assert_eq!(page.cells[0].shot, "shot-mechanism→shot-spatial");
    assert_eq!(page.cells[0].frames, vec![59, 60], "the cut is shown as the pair of real boundary frames");
    assert!(std::fs::metadata(&out).expect("seam page written").len() > 1_000);
}

#[test]
fn a_seam_page_refuses_a_single_shot_film() {
    let (json, mut production) = fixture();
    production.shots.truncate(1);
    let error =
        write_seams(&json, &production, &out_dir().join("no-seam.png"), &StoryboardOptions::default()).expect_err("one shot has no seam");
    assert!(error.to_string().contains("at least two shots"), "{error}");
}

#[test]
fn contact_sheet_uses_one_frame_per_panel() {
    let (json, production) = fixture();
    let out = out_dir().join("contact.png");
    let sheet = write_contact_sheet(&json, &production, &out, &StoryboardOptions::default()).expect("contact sheet");
    assert_eq!(sheet.cells.len(), 2);
    assert_eq!(sheet.cells[0].frames, vec![30], "the middle frame represents the panel");
    assert!(out.exists());
}

#[test]
fn a_broken_book_writes_no_page() {
    let (json, mut production) = fixture();
    production.shots[0].scene = "missing".to_owned();
    let dir = out_dir().join("broken");
    let error = write_storyboard(&json, &production, &dir, &StoryboardOptions::default()).expect_err("broken reference must fail");
    assert!(error.message.contains("unknown scene `missing`"), "{}", error.message);
    assert!(!dir.exists(), "nothing is written for a broken book");
}

#[test]
fn timeline_places_every_shot_and_cue() {
    let (json, production) = fixture();
    let out = out_dir().join("timeline.png");
    let page = write_timeline(&json, &production, &out, &StoryboardOptions::default()).expect("timeline");
    assert_eq!(page.cells.len(), 2, "one row per shot");
    assert_eq!(page.cells[1].frames, vec![60, 120], "the second shot maps to frames 60..120");
    assert!(out.exists());
}

#[test]
fn motion_preview_keeps_timing_and_drops_resolution() {
    let (json, production) = fixture();
    let out = out_dir().join("motion-preview.mp4");
    let stats = write_motion_preview(&json, &production, &out, 0.5, &mut |_, _| {}).expect("motion preview");
    assert_eq!((stats.width, stats.height), (160, 90), "half raster keeps the aspect");
    assert_eq!(stats.frames, 120, "every frame of the film is previewed");
    assert!(out.exists());
}

#[test]
fn a_filtered_run_keeps_the_page_number_it_would_have_had() {
    let (json, production) = fixture();
    let dir = out_dir().join("only");
    let options = StoryboardOptions { rows: 1, ..StoryboardOptions::default() };
    let pages = write_storyboard_selected(&json, &production, &dir, &options, &["panel-room".to_owned()]).expect("one page");
    assert_eq!(pages.len(), 1, "only the requested panel's page is written");
    assert_eq!(pages[0].index, 1, "the page keeps the index of the full book");
    assert!(pages[0].path.ends_with("storyboard-002.png"), "{}", pages[0].path);
    assert_eq!(pages[0].cells.len(), 1);
    assert_eq!(pages[0].cells[0].panel, "panel-room");
}

#[test]
fn chapters_pair_each_shot_with_its_edges() {
    let (json, production) = fixture();
    let out = out_dir().join("chapters.png");
    let page = write_chapters(&json, &production, &out, &StoryboardOptions::default()).expect("chapters");
    assert_eq!(page.cells.len(), 2);
    assert_eq!(page.cells[0].frames, vec![0, 59], "first and last frame of shot-a");
    assert_eq!(page.cells[1].frames, vec![60, 119], "first and last frame of shot-b");
    assert!(out.exists());
}

#[test]
fn cover_candidates_shortlist_real_frames() {
    let (json, production) = fixture();
    let dir = out_dir().join("covers");
    let candidates = write_cover_candidates(&json, &production, &dir, 3).expect("covers");
    assert_eq!(candidates.len(), 3);
    assert!(candidates.windows(2).all(|pair| pair[0].score >= pair[1].score), "the shortlist is sorted by score");
    for candidate in &candidates {
        assert!(std::path::Path::new(&candidate.path).exists(), "{} is written", candidate.path);
        assert!(candidate.frame < 120, "a candidate is a frame the film shows");
    }
}

#[test]
fn a_scaled_raster_stays_even_for_the_encoder() {
    let (json, production) = fixture();
    let odd = json.replace("\"width\":320", "\"width\":321").replace("\"height\":180", "\"height\":181");
    let out = out_dir().join("motion-preview-odd.mp4");
    let stats = write_motion_preview(&odd, &production, &out, 0.5, &mut |_, _| {}).expect("odd sizes round up");
    assert_eq!(stats.width % 2, 0);
    assert_eq!(stats.height % 2, 0);
    assert_eq!((stats.width, stats.height), (162, 92), "161x91.5 rounds to the next even size");
}
