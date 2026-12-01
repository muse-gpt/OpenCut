//! Migrated from boost.rs `projects/media/media.scene/src/design.rs` at `fc1619cb3a04`.
//! Owner: OpenCut. Upstream keeps production code and public contracts only.
//! This file is the authoritative detailed regression for that unit.

use media_scene::*;


    fn project(json: serde_json::Value) -> Project {
        serde_json::from_value(json).expect("project parses")
    }

    fn base_project(scene_design: Option<serde_json::Value>, color: &str) -> serde_json::Value {
        let mut scene = serde_json::json!({
            "start": 0,
            "duration": 30,
            "background": { "kind": "solid", "color": color },
            "items": [{
                "kind": "text", "at": 0, "dur": 30, "content": "MV", "size": 40.0,
                "color": color, "x": 0.5, "y": 0.5
            }]
        });
        if let Some(design) = scene_design {
            scene["design"] = design;
        }
        serde_json::json!({
            "width": 320,
            "height": 180,
            "fps": 30,
            "duration_frames": 30,
            "scenes": [scene],
            "design": {
                "colors": [
                    { "role": "ink", "value": "#e6eefa" },
                    { "role": "accent", "value": "#7aa2ff", "locked": true }
                ]
            }
        })
    }

    #[test]
    fn project_tokens_rewrite_fields_and_report_references() {
        let mut project = project(base_project(None, "$accent"));
        let report = resolve_design(&mut project).expect("design resolves");
        assert_eq!(report.colors.len(), 2);
        assert_eq!(report.roles(), vec!["accent"]);
        assert_eq!(report.affected_scenes("accent"), vec![0]);
        assert!(report.colors.iter().all(|entry| entry.value == "#7aa2ff"));
        match &project.scenes[0].background {
            Background::Solid { color } => assert_eq!(color, "#7aa2ff"),
            other => panic!("unexpected background: {other:?}"),
        }
        match &project.scenes[0].items[0].item {
            Item::Text { color, .. } => assert_eq!(color, "#7aa2ff"),
            other => panic!("unexpected item: {other:?}"),
        }
    }

    #[test]
    fn scene_card_overrides_unlocked_roles_only() {
        let design = serde_json::json!({ "colors": [{ "role": "ink", "value": "#ffffff" }] });
        let mut project = project(base_project(Some(design), "$ink"));
        let report = resolve_design(&mut project).expect("scene override resolves");
        assert!(report.colors.iter().all(|entry| entry.source == ColorSource::Scene));
        assert!(report.colors.iter().all(|entry| entry.value == "#ffffff"));
    }

    #[test]
    fn locked_role_rejects_scene_override() {
        let design = serde_json::json!({ "colors": [{ "role": "accent", "value": "#ff0000" }] });
        let mut project = project(base_project(Some(design), "$accent"));
        let error = resolve_design(&mut project).expect_err("locked role must not be overridden");
        assert_eq!(error.code(), "invalid_scene");
        assert!(error.message.contains("locked"), "{error}");
        assert!(error.message.contains("accent"), "{error}");
        assert!(error.message.contains("scene 0"), "{error}");
    }

    #[test]
    fn unknown_tokens_are_explicit_errors_with_location() {
        let mut project = project(base_project(None, "$missing"));
        let error = resolve_design(&mut project).expect_err("unknown role");
        assert_eq!(error.code(), "invalid_scene");
        assert!(error.message.contains("unknown color `missing`"), "{error}");
        assert!(error.message.contains("scenes[0].background.color"), "{error}");
    }

    #[test]
    fn duplicate_roles_and_non_color_values_are_rejected() {
        let mut duplicate = project(serde_json::json!({
            "width": 320, "height": 180, "fps": 30, "duration_frames": 30, "scenes": [],
            "design": { "colors": [
                { "role": "ink", "value": "#fff" },
                { "role": "ink", "value": "#000" }
            ] }
        }));
        let error = resolve_design(&mut duplicate).expect_err("duplicate role");
        assert!(error.message.contains("duplicate"), "{error}");

        let mut bad_value = project(serde_json::json!({
            "width": 320, "height": 180, "fps": 30, "duration_frames": 30, "scenes": [],
            "design": { "colors": [{ "role": "ink", "value": "not-a-color" }] }
        }));
        let error = resolve_design(&mut bad_value).expect_err("invalid value");
        assert!(error.message.contains("not #rgb"), "{error}");
    }

    #[test]
    fn nested_layers_and_components_report_their_own_paths() {
        let json = serde_json::json!({
            "width": 320, "height": 180, "fps": 30, "duration_frames": 30,
            "scenes": [{
                "start": 0, "duration": 30,
                "items": [{
                    "kind": "layer", "at": 0, "dur": 30, "zoom_from": 1.0, "zoom_to": 1.0,
                    "items": [{ "kind": "glow", "at": 0, "dur": 30, "x": 0.5, "y": 0.5,
                                "radius": 0.3, "color": "$accent", "id": "halo" }]
                }]
            }],
            "components": [{
                "id": "badge",
                "items": [{ "kind": "shape", "at": 0, "dur": 10, "shape": "rect",
                            "x": 0.1, "y": 0.1, "w": 0.2, "h": 0.2, "color": "$accent" }]
            }],
            "design": { "colors": [{ "role": "accent", "value": "#7aa2ff" }] }
        });
        let mut project = project(json);
        let report = resolve_design(&mut project).expect("nested design resolves");
        let scene_ref = report.colors.iter().find(|entry| entry.scene == Some(0)).expect("scene ref");
        assert!(scene_ref.path.contains("items[0].items[0](halo)"), "{}", scene_ref.path);
        assert!(scene_ref.path.ends_with(".color"), "{}", scene_ref.path);
        assert_eq!(scene_ref.node.as_ref().map(NodeId::as_str), Some("halo"));
        let component_ref = report.colors.iter().find(|entry| entry.scene.is_none()).expect("component ref");
        assert!(component_ref.path.starts_with("components[0]"), "{}", component_ref.path);
    }

    #[test]
    fn concrete_colors_are_untouched_and_unreported() {
        let mut project = project(base_project(None, "#123456"));
        let report = resolve_design(&mut project).expect("no tokens is fine");
        assert!(report.colors.is_empty());
        assert!(report.roles().is_empty());
        match &project.scenes[0].background {
            Background::Solid { color } => assert_eq!(color, "#123456"),
            other => panic!("unexpected background: {other:?}"),
        }
    }
