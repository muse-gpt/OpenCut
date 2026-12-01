//! Migrated from boost.rs `projects/media/media.scene/src/production.rs` at `fc1619cb3a04`.
//! Owner: OpenCut. Upstream keeps production code and public contracts only.
//! This file is the authoritative detailed regression for that unit.

use media_scene::*;


    use serde_json::json;

    fn project_with(two_scenes: bool) -> Project {
        let mechanism = json!({
            "id": "mechanism",
            "start": 0,
            "duration": 90,
            "background": { "kind": "solid", "color": "#0b1220" },
            "items": []
        });
        let spatial = json!({
            "id": "spatial",
            "start": 90,
            "duration": 120,
            "background": { "kind": "solid", "color": "#101820" },
            "items": []
        });
        let scenes = if two_scenes { vec![mechanism, spatial] } else { vec![mechanism] };
        serde_json::from_value(json!({
            "width": 1920, "height": 1080, "fps": 30, "duration_frames": 210,
            "scenes": scenes,
            "audio": null
        }))
        .expect("project")
    }

    #[test]
    fn abstract_and_spatial_scenes_share_one_book() {
        let production = Production {
            project: project_with(true),
            assets: vec![Asset {
                id: AssetId::new("bg-deck").unwrap(),
                path: "assets/deck.png".to_owned(),
                kind: AssetKind::Image,
                digest: "sha256:aa".to_owned(),
                source: AssetSource::File,
            }],
            shots: vec![
                Shot {
                    id: ShotId::new("shot-mechanism").unwrap(),
                    scene: "mechanism".to_owned(),
                    locked: false,
                    panels: vec![Panel {
                        id: PanelId::new("panel-1").unwrap(),
                        range: [0, 30],
                        purpose: "show the request entering".to_owned(),
                        composition: "node graph, left to right".to_owned(),
                        dialogue: Some("先看请求怎么进来".to_owned()),
                        camera: Some("push in from 1.0 to 1.2".to_owned()),
                        sound: Some("typing starts".to_owned()),
                        safe_area: Some([0.08, 0.08, 0.92, 0.86]),
                        witness: Vec::new(),
                        notes: Vec::new(),
                    }],
                },
                Shot {
                    id: ShotId::new("shot-spatial").unwrap(),
                    scene: "spatial".to_owned(),
                    locked: true,
                    panels: vec![Panel {
                        id: PanelId::new("panel-2").unwrap(),
                        range: [0, 60],
                        purpose: "establish the room".to_owned(),
                        composition: "wide, foreground props".to_owned(),
                        dialogue: None,
                        camera: None,
                        sound: None,
                        safe_area: None,
                        witness: Vec::new(),
                        notes: vec!["keep the window light".to_owned()],
                    }],
                },
            ],
            cues: vec![Cue {
                id: CueId::new("cue-1").unwrap(),
                shot: ShotId::new("shot-mechanism").unwrap(),
                range: [0, 30],
                text: "先看请求怎么进来".to_owned(),
                speaker: Some("narration".to_owned()),
                timing: CueTiming::Estimated,
            }],
            tasks: vec![Task {
                id: TaskId::new("render").unwrap(),
                capability: "media.render".to_owned(),
                input: "project:1".to_owned(),
                config: "h264/aac".to_owned(),
                deps: Vec::new(),
                outputs: vec!["out/master.mp4".to_owned()],
            }],
            runs: Vec::new(),
            delivery: vec![Delivery {
                name: "master".to_owned(),
                container: "mp4".to_owned(),
                video: Some("h264".to_owned()),
                audio: Some("aac".to_owned()),
                subtitle: Some("srt".to_owned()),
            }],
        };
        production.validate().expect("both scenes are representable");

        let wire = serde_json::to_string(&production).expect("serialize");
        let back: Production = serde_json::from_str(&wire).expect("deserialize");
        assert_eq!(back.shots.len(), 2);
        assert_eq!(back.cues[0].shot.as_str(), "shot-mechanism");
        assert_eq!(back.assets[0].path, "assets/deck.png");
    }

    #[test]
    fn a_film_without_shots_needs_no_scene_ids() {
        let mut project = project_with(false);
        project.scenes[0].id = None;
        Production::new(project).validate().expect("a render-only film stays valid");
    }

    #[test]
    fn unknown_references_are_reported() {
        let mut production = Production::new(project_with(false));
        production.shots.push(Shot { id: ShotId::new("shot-a").unwrap(), scene: "missing".to_owned(), locked: false, panels: Vec::new() });
        production.cues.push(Cue {
            id: CueId::new("cue-a").unwrap(),
            shot: ShotId::new("shot-nowhere").unwrap(),
            range: [0, 10],
            text: "hello".to_owned(),
            speaker: None,
            timing: CueTiming::Measured { source: "recording".to_owned() },
        });
        let error = production.validate().expect_err("broken references must fail");
        assert!(error.message.contains("unknown scene `missing`"), "{}", error.message);
        assert!(error.message.contains("unknown shot `shot-nowhere`"), "{}", error.message);
    }

    #[test]
    fn ids_are_validated_on_construction_and_deserialization() {
        assert!(ShotId::new(" shot-a").is_err(), "padded ids alias another handle");
        assert!(ShotId::new("shot a").is_err(), "spaces do not survive a path or key");
        let empty = serde_json::from_value::<ShotId>(json!("")).expect_err("deserialization validates too");
        assert!(empty.to_string().contains("must not be empty"), "{empty}");
        let padded = serde_json::from_value::<ShotId>(json!(" ")).expect_err("padded handles are rejected");
        assert!(padded.to_string().contains("must not be padded"), "{padded}");
    }

    #[test]
    fn asset_paths_stay_inside_the_production_root() {
        let mut production = Production::new(project_with(false));
        production.assets.push(Asset {
            id: AssetId::new("leak").unwrap(),
            path: "../elsewhere/secret.png".to_owned(),
            kind: AssetKind::Image,
            digest: "sha256:bb".to_owned(),
            source: AssetSource::File,
        });
        production.assets.push(Asset {
            id: AssetId::new("absolute").unwrap(),
            path: "E:\\media\\deck.png".to_owned(),
            kind: AssetKind::Image,
            digest: "sha256:cc".to_owned(),
            source: AssetSource::File,
        });
        let error = production.validate().expect_err("escaping paths must fail");
        assert!(error.message.contains("escapes the production root"), "{}", error.message);
        assert!(error.message.contains("must be relative"), "{}", error.message);
    }

    #[test]
    fn task_cycles_and_output_collisions_are_reported() {
        let mut production = Production::new(project_with(false));
        let task = |id: &str, deps: Vec<&str>, output: &str| Task {
            id: TaskId::new(id).unwrap(),
            capability: "media.render".to_owned(),
            input: "project:1".to_owned(),
            config: "default".to_owned(),
            deps: deps.into_iter().map(|dep| TaskId::new(dep).unwrap()).collect(),
            outputs: vec![output.to_owned()],
        };
        production.tasks.push(task("a", vec!["b"], "out/a.mp4"));
        production.tasks.push(task("b", vec!["a"], "out/a.mp4"));
        let error = production.validate().expect_err("cycles and collisions must fail");
        assert!(error.message.contains("dependency cycle"), "{}", error.message);
        assert!(error.message.contains("both write `out/a.mp4`"), "{}", error.message);
    }

    #[test]
    fn only_a_current_success_clears_a_task() {
        let mut production = Production::new(project_with(false));
        let task = Task {
            id: TaskId::new("render").unwrap(),
            capability: "media.render".to_owned(),
            input: "project:1".to_owned(),
            config: "h264/aac".to_owned(),
            deps: Vec::new(),
            outputs: vec!["out/master.mp4".to_owned()],
        };
        production.tasks.push(task.clone());
        assert_eq!(production.pending_tasks().len(), 1, "a declared task with no run is pending");

        production.runs.push(TaskRun::cancelled(&task));
        assert_eq!(production.pending_tasks().len(), 1, "a cancelled run publishes nothing");
        assert!(production.fresh_tasks().is_empty());

        production.runs.push(TaskRun::succeeded(&task, task.outputs.clone()));
        production.validate().expect("a complete run is a valid record");
        assert!(production.pending_tasks().is_empty(), "the latest attempt is current");
        assert_eq!(production.fresh_tasks().len(), 1);

        production.tasks[0].input = "project:2".to_owned();
        assert_eq!(production.pending_tasks().len(), 1, "a newer input re-pends the task");
    }

    #[test]
    fn a_run_cannot_claim_outputs_it_did_not_publish() {
        let mut production = Production::new(project_with(false));
        let task = Task {
            id: TaskId::new("render").unwrap(),
            capability: "media.render".to_owned(),
            input: "project:1".to_owned(),
            config: "h264/aac".to_owned(),
            deps: Vec::new(),
            outputs: vec!["out/master.mp4".to_owned()],
        };
        production.tasks.push(task);
        production.runs.push(TaskRun::succeeded(&production.tasks[0], vec!["out/other.mp4".to_owned()]));
        production.runs.push(TaskRun { task: TaskId::new("ghost").unwrap(), ..TaskRun::cancelled(&production.tasks[0]) });
        production.runs.push(TaskRun { status: TaskStatus::Failed, failure: None, ..TaskRun::cancelled(&production.tasks[0]) });

        let problems = production.problems();
        assert!(problems.iter().any(|p| p.contains("but the task declares")), "{problems:?}");
        assert!(problems.iter().any(|p| p.contains("unknown task `ghost`")), "{problems:?}");
        assert!(problems.iter().any(|p| p.contains("failed without a stable code")), "{problems:?}");
    }

    /// A panel names the scene nodes its evidence lives in, so a renamed node
    /// or a node that is off screen for the whole panel is caught before review.
    #[test]
    fn a_panel_names_the_nodes_its_evidence_lives_in() {
        let project: Project = serde_json::from_value(json!({
            "width": 640, "height": 360, "fps": 30, "duration_frames": 60,
            "scenes": [{
                "id": "a", "start": 0, "duration": 60,
                "background": { "kind": "solid", "color": "#101820" },
                "items": [{
                    "kind": "text", "id": "late", "at": 30, "dur": 30,
                    "content": "x", "x": 0.5, "y": 0.5, "size": 20, "color": "#ffffff"
                }]
            }],
            "audio": null
        }))
        .expect("project");
        let panel = |id: &str, range: [u32; 2], witness: &[&str]| Panel {
            id: PanelId::new(id).unwrap(),
            range,
            purpose: "see it".to_owned(),
            composition: "wide".to_owned(),
            dialogue: None,
            camera: None,
            sound: None,
            safe_area: None,
            witness: witness.iter().map(|id| NodeId::new(*id).unwrap()).collect(),
            notes: Vec::new(),
        };
        let mut production = Production::new(project);
        production.shots.push(Shot {
            id: ShotId::new("s1").unwrap(),
            scene: "a".to_owned(),
            locked: false,
            panels: vec![
                panel("on-screen", [30, 60], &["late"]),
                panel("renamed", [0, 30], &["ghost"]),
                panel("off-screen", [0, 30], &["late"]),
            ],
        });

        let problems = production.problems();
        assert!(problems.iter().any(|p| p.contains("has no such node")), "{problems:?}");
        assert!(problems.iter().any(|p| p.contains("off screen in frames 0–30")), "{problems:?}");
        assert!(!problems.iter().any(|p| p.contains("`on-screen`")), "a live node inside the panel is accepted: {problems:?}");
    }

    /// A safe area is a promise about what the audience sees, so a witness
    /// parked outside it for the whole panel is a contradiction, while a node
    /// that drifts through it is not.
    #[test]
    fn a_witness_must_reach_the_panel_safe_area() {
        let project: Project = serde_json::from_value(json!({
            "width": 640, "height": 360, "fps": 30, "duration_frames": 60,
            "scenes": [{
                "id": "a", "start": 0, "duration": 60,
                "background": { "kind": "solid", "color": "#101820" },
                "items": [
                    { "kind": "text", "id": "inside", "at": 0, "dur": 60, "content": "x", "x": 0.5, "y": 0.5, "size": 20, "color": "#ffffff" },
                    { "kind": "text", "id": "parked", "at": 0, "dur": 60, "content": "x", "x": 0.97, "y": 0.5, "size": 20, "color": "#ffffff" },
                    {
                        "kind": "text", "id": "crossing", "at": 0, "dur": 60, "content": "x", "x": 0.1, "y": 0.5, "size": 20, "color": "#ffffff",
                        "anim": { "x": { "keys": [{ "at": 0, "value": 0.1 }, { "at": 60, "value": 0.9 }] } }
                    }
                ]
            }],
            "audio": null
        }))
        .expect("project");
        let mut production = Production::new(project);
        production.shots.push(Shot {
            id: ShotId::new("s1").unwrap(),
            scene: "a".to_owned(),
            locked: false,
            panels: vec![
                Panel {
                    id: PanelId::new("p-in").unwrap(),
                    range: [0, 60],
                    purpose: "see it".to_owned(),
                    composition: "wide".to_owned(),
                    dialogue: None,
                    camera: None,
                    sound: None,
                    safe_area: Some([0.08, 0.08, 0.92, 0.86]),
                    witness: vec![NodeId::new("inside").unwrap(), NodeId::new("crossing").unwrap()],
                    notes: Vec::new(),
                },
                Panel {
                    id: PanelId::new("p-out").unwrap(),
                    range: [0, 60],
                    purpose: "see it".to_owned(),
                    composition: "wide".to_owned(),
                    dialogue: None,
                    camera: None,
                    sound: None,
                    safe_area: Some([0.08, 0.08, 0.92, 0.86]),
                    witness: vec![NodeId::new("parked").unwrap()],
                    notes: Vec::new(),
                },
            ],
        });

        let problems = production.problems();
        assert!(problems.iter().any(|p| p.contains("p-out") && p.contains("parked") && p.contains("stays outside the safe area")), "{problems:?}");
        assert!(!problems.iter().any(|p| p.contains("inside") || p.contains("crossing")), "a static node inside and a drifting node through the safe box pass: {problems:?}");
    }

    #[test]
    fn cache_freshness_compares_fingerprints_not_files() {
        let task = Task {
            id: TaskId::new("render").unwrap(),
            capability: "media.render".to_owned(),
            input: "project:1".to_owned(),
            config: "h264/aac".to_owned(),
            deps: Vec::new(),
            outputs: vec!["out/master.mp4".to_owned()],
        };
        assert!(task.is_fresh("project:1", "h264/aac"));
        assert!(!task.is_fresh("project:2", "h264/aac"), "a newer project revision invalidates the cache");
        assert!(!task.is_fresh("project:1", "h264/flac"), "a changed delivery config invalidates the cache");
        let anonymous = Task { input: String::new(), ..task };
        assert!(!anonymous.is_fresh("", "h264/aac"), "a task without inputs is never fresh");
    }

    #[test]
    fn a_voice_task_is_keyed_by_cue_and_invalidated_by_engine_upgrade() {
        let mut production = Production::new(project_with(false));
        let cue = CueId::new("cue-1").unwrap();
        let id = production.plan_voice_task(&cue, "edge-tts", "7.0.0", "req-a", "audio/cue-1.wav").expect("plan");
        assert_eq!(id.as_str(), "voice-cue-1");
        assert_eq!(production.tasks.len(), 1);
        assert_eq!(production.tasks[0].capability, "media.voice");
        assert!(production.problems().is_empty(), "{:?}", production.problems());

        // Re-planning the same cue replaces the entry instead of adding a copy.
        production.plan_voice_task(&cue, "edge-tts", "7.0.1", "req-a", "audio/cue-1.wav").expect("replan");
        assert_eq!(production.tasks.len(), 1);
        let last = production.runs.iter().rev().find(|run| run.task == id);
        assert!(last.is_none(), "no attempt exists yet");
        let current = TaskRun::succeeded(&production.tasks[0], vec!["audio/cue-1.wav".to_owned()]);
        assert!(current.is_current(&production.tasks[0]));
        let upgraded = production.tasks[0].is_fresh("req-a", "edge-tts 7.0.0");
        assert!(!upgraded, "the previous engine version is stale even with the same text");
    }

    #[test]
    fn a_frame_lookup_names_the_shot_panel_and_cue_on_screen() {
        let panel = |id: &str, range: [u32; 2]| Panel {
            id: PanelId::new(id).unwrap(),
            range,
            purpose: String::new(),
            composition: String::new(),
            dialogue: None,
            camera: None,
            sound: None,
            safe_area: None,
            witness: Vec::new(),
            notes: Vec::new(),
        };
        let production = Production {
            project: project_with(true),
            assets: Vec::new(),
            shots: vec![
                Shot {
                    id: ShotId::new("shot-mechanism").unwrap(),
                    scene: "mechanism".to_owned(),
                    locked: false,
                    panels: vec![panel("panel-1", [0, 90])],
                },
                Shot {
                    id: ShotId::new("shot-spatial").unwrap(),
                    scene: "spatial".to_owned(),
                    locked: false,
                    panels: vec![panel("panel-2", [0, 60])],
                },
            ],
            cues: vec![Cue {
                id: CueId::new("cue-1").unwrap(),
                shot: ShotId::new("shot-mechanism").unwrap(),
                range: [0, 30],
                text: "先看请求".to_owned(),
                speaker: None,
                timing: CueTiming::Estimated,
            }],
            tasks: Vec::new(),
            runs: Vec::new(),
            delivery: Vec::new(),
        };

        let second = production.at_frame(120);
        assert_eq!(second.shots, vec!["shot-spatial"], "the second scene starts at frame 90 and its panel covers 90..150");
        assert_eq!(second.panels, vec!["panel-2"]);
        assert!(second.cues.is_empty(), "no cue covers the spatial shot");

        let first = production.at_frame(10);
        assert_eq!(first.shots, vec!["shot-mechanism"]);
        assert_eq!(first.panels, vec!["panel-1"]);
        assert_eq!(first.cues, vec!["cue-1"]);

        let outside = production.at_frame(5000);
        assert!(outside.shots.is_empty() && outside.panels.is_empty() && outside.cues.is_empty());
    }

    #[test]
    fn a_voice_task_refuses_an_output_outside_the_root() {
        let mut production = Production::new(project_with(false));
        let cue = CueId::new("cue-1").unwrap();
        assert!(production.plan_voice_task(&cue, "edge-tts", "7.0.0", "req-a", "../escape.wav").is_err());
        assert!(production.plan_voice_task(&cue, "edge-tts", "7.0.0", "req-a", "C:/temp/x.wav").is_err());
        assert!(production.plan_voice_task(&cue, "edge-tts", "7.0.0", "  ", "audio/cue-1.wav").is_err());
    }
