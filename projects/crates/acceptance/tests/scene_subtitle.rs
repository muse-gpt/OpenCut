//! Migrated from boost.rs `projects/media/media.scene/src/subtitle.rs` at `fc1619cb3a04`.
//! Owner: OpenCut. Upstream keeps production code and public contracts only.
//! This file is the authoritative detailed regression for that unit.

use media_scene::*;
use media_types::TimeBase;


    fn time_base() -> TimeBase {
        TimeBase::from_fps(30)
    }

    #[test]
    fn lines_break_on_punctuation() {
        let lines = wrap_text("先看请求怎么进来，再看它怎么失败", 12, 2).expect("two lines");
        assert_eq!(lines.len(), 2);
        assert!(lines[0].ends_with('，'), "{lines:?}");
    }

    #[test]
    fn too_many_lines_is_an_error_instead_of_smaller_type() {
        let error = wrap_text("这是一段明显超过两行容量的中文长句，用来验证换行上限", 8, 2).expect_err("too long");
        assert!(error.message.contains("more than 2"), "{}", error.message);
    }

    #[test]
    fn srt_and_vtt_share_the_same_time_split() {
        let cues = vec![AbsoluteCue {
            id: CueId::new("c1").unwrap(), start: 0, end: 30, lines: vec!["你好".to_owned()], anchor: CueAnchor::Bottom
        }];
        assert_eq!(to_srt(&cues, time_base()), "1\n00:00:00,000 --> 00:00:01,000\n你好\n\n");
        assert!(to_webvtt(&cues, time_base()).contains("00:00:00.000 --> 00:00:01.000"));
    }

    #[test]
    fn a_fast_cue_is_refused_with_its_handle() {
        let cues = vec![AbsoluteCue {
            id: CueId::new("crowded").unwrap(), start: 0, end: 6, lines: vec!["这一句太快了根本读不完".to_owned()], anchor: CueAnchor::Bottom
        }];
        let error = check_reading(&cues, &SubtitleStyle::default(), time_base()).expect_err("too fast");
        assert!(error.message.contains("crowded"), "{}", error.message);
    }

    fn book() -> (Project, Production) {
        use media_scene::production::{CueTiming, Panel, PanelId, Shot, ShotId};
        use serde_json::json;

        let project: Project = serde_json::from_value(json!({
            "width": 320, "height": 180, "fps": 30, "duration_frames": 120,
            "scenes": [
                { "id": "a", "start": 0, "duration": 60, "background": { "kind": "solid", "color": "#101820" }, "items": [] },
                { "id": "b", "start": 60, "duration": 60, "background": { "kind": "solid", "color": "#202830" }, "items": [] }
            ],
            "audio": null
        }))
        .expect("project");
        let mut production = Production::new(project.clone());
        production.shots.push(Shot {
            id: ShotId::new("s1").unwrap(),
            scene: "a".to_owned(),
            locked: false,
            panels: vec![Panel {
                id: PanelId::new("p1").unwrap(),
                range: [0, 60],
                purpose: "open".to_owned(),
                composition: "wide".to_owned(),
                dialogue: Some("先看".to_owned()),
                camera: None,
                sound: None,
                safe_area: None,
                witness: Vec::new(),
                notes: Vec::new(),
            }],
        });
        production.cues.push(Cue {
            id: CueId::new("c1").unwrap(),
            shot: ShotId::new("s1").unwrap(),
            range: [0, 60],
            text: "先看".to_owned(),
            speaker: None,
            timing: CueTiming::Measured { source: "recording".to_owned() },
        });
        (project, production)
    }

    #[test]
    fn a_revision_keeps_identity_and_names_the_affected_panel() {
        let (project, production) = book();
        let revision = revise_cue(&project, &production, &CueId::new("c1").unwrap(), "先看请求", &SubtitleStyle::default()).expect("revision");
        assert_eq!(revision.cue.as_str(), "c1");
        assert_eq!(revision.range, [0, 60]);
        assert_eq!(revision.lines.expect("fits"), vec!["先看请求".to_owned()]);
        assert_eq!(revision.shots, vec!["s1".to_owned()]);
        assert_eq!(revision.panels, vec!["p1".to_owned()]);
        assert!(revision.reading.is_none());
    }

    #[test]
    fn a_revision_that_outgrows_its_lines_reports_the_reason() {
        let (project, production) = book();
        let long = "这一段明显超过两行十八字的容量所以要被拒绝而不是缩字号并且继续加长保证一定超出限制范围";
        let revision = revise_cue(&project, &production, &CueId::new("c1").unwrap(), long, &SubtitleStyle::default()).expect("revision");
        let error = revision.lines.expect_err("too many lines");
        assert!(error.contains("more than 2"), "{error}");
        assert_eq!(revision.panels, vec!["p1".to_owned()], "the affected page is still reported");
    }

    #[test]
    fn editing_an_unknown_cue_is_an_error() {
        let (project, production) = book();
        let error = revise_cue(&project, &production, &CueId::new("ghost").unwrap(), "x", &SubtitleStyle::default()).expect_err("unknown cue");
        assert!(error.message.contains("ghost"), "{}", error.message);
    }
