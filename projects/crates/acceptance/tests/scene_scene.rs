//! Migrated from boost.rs `projects/media/media.scene/src/scene.rs` at `fc1619cb3a04`.
//! Owner: OpenCut. Upstream keeps production code and public contracts only.
//! This file is the authoritative detailed regression for that unit.

use media_scene::*;


    /// A fully declared chart survives the wire round trip unchanged.
    #[test]
    fn chart_wire_round_trip() {
        let json = serde_json::json!({
            "kind": "chart", "at": 0, "dur": 30,
            "x": 0.5, "y": 0.5, "w": 0.75, "h": 0.625,
            "fade_in": 8, "fade_out": 8,
            "domain": [0.0, 2.0],
            "bars": [{ "values": [1.0, 2.0], "color": "#7aa2ff" }],
            "lines": [{ "points": [0.5, 1.5], "color": "#e8b86d", "stroke": 4.0 }],
            "axis": "#5d6f8c", "grid": "#22304c",
            "y_ticks": [{ "value": 1.0, "label": "1" }],
            "x_labels": ["a", "b"],
            "label_size": 18.0,
            "progress": 0.5,
            "value_labels": true,
            "value_decimals": 2
        });
        let item: Item = serde_json::from_value(json.clone()).expect("chart parses");
        let back = serde_json::to_value(&item).expect("chart serializes");
        assert_eq!(json, back);
    }

    /// A chart with only the box and timing takes every documented default.
    #[test]
    fn chart_defaults() {
        let minimal = serde_json::json!({
            "kind": "chart", "at": 0, "dur": 30,
            "x": 0.5, "y": 0.5, "w": 0.8, "h": 0.6
        });
        let item: Item = serde_json::from_value(minimal).expect("minimal chart parses");
        let back = serde_json::to_value(&item).expect("chart serializes");
        assert_eq!(back["domain"], serde_json::json!([0.0, 1.0]));
        assert_eq!(back["fade_in"], serde_json::json!(10));
        assert_eq!(back["fade_out"], serde_json::json!(10));
        assert_eq!(back["label_size"], serde_json::json!(22.0));
        assert_eq!(back["progress"], serde_json::json!(1.0));
        assert_eq!(back["bars"], serde_json::json!([]));
        assert_eq!(back["lines"], serde_json::json!([]));
        assert_eq!(back["y_ticks"], serde_json::json!([]));
        assert_eq!(back["x_labels"], serde_json::json!([]));
        assert!(back["axis"].is_null());
        assert!(back["grid"].is_null());
        assert_eq!(back["value_labels"], serde_json::json!(false));
        assert!(back["value_decimals"].is_null());
    }

    /// A line series omits its stroke width independently of the color.
    #[test]
    fn line_series_defaults_stroke() {
        let series: LineSeries =
            serde_json::from_value(serde_json::json!({ "points": [0.1], "color": "#ffffff" })).expect("line series parses");
        assert_eq!(series.stroke, 3.0);
    }

    /// A fully declared callout survives the wire round trip unchanged.
    #[test]
    fn callout_wire_round_trip() {
        let json = serde_json::json!({
            "kind": "callout", "at": 4, "dur": 40,
            "ax": 0.25, "ay": 0.75, "x": 0.5, "y": 0.25,
            "text": "960 GB/s", "note": "measured",
            "size": 30.0, "color": "#e8b86d", "text_color": "#0d1526",
            "panel": "#e8b86d", "elbow": false, "progress": 0.5,
            "fade_in": 6, "fade_out": 6
        });
        let item: Item = serde_json::from_value(json.clone()).expect("callout parses");
        let back = serde_json::to_value(&item).expect("callout serializes");
        assert_eq!(json, back);
    }

    /// A callout with only the anchor, label and timing takes the documented
    /// defaults: an elbow leader at full reveal.
    #[test]
    fn callout_defaults() {
        let minimal = serde_json::json!({
            "kind": "callout", "at": 0, "dur": 30,
            "ax": 0.2, "ay": 0.7, "x": 0.6, "y": 0.3, "text": "note"
        });
        let item: Item = serde_json::from_value(minimal).expect("minimal callout parses");
        let back = serde_json::to_value(&item).expect("callout serializes");
        assert_eq!(back["elbow"], serde_json::json!(true));
        assert_eq!(back["progress"], serde_json::json!(1.0));
        assert_eq!(back["size"], serde_json::json!(26.0));
        assert_eq!(back["fade_in"], serde_json::json!(10));
        assert_eq!(back["fade_out"], serde_json::json!(10));
        assert!(back["note"].is_null());
        assert!(back["color"].is_null());
        assert!(back["text_color"].is_null());
        assert!(back["panel"].is_null());
    }
