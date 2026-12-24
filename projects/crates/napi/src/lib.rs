//! Node-API capability surface for OpenCut.
//!
//! The N-API module is the only implementation path used by the CLI and the
//! TypeScript authoring surface. It moves scene data between JavaScript and
//! the render core and contains no platform `cfg` branches.

#![deny(missing_docs)]

use film_host::{json_to_js, optional_string, render_range_cached};
use media::render::{FrameRange, RenderOptions};
use serde_json::json;
use wae::{CallContext, Error, JsValue, Result, function};

/// Product identity the loader uses to reject the other brand's sidecar.
const BRAND: &str = "open-cut";

/// Product-specific entry names, alongside the shared `film-host` entries.
const LOCAL_ENTRIES: &[&str] = &[
    "version",
    "brand",
    "entries",
    "build",
    "gpuStatus",
    "gpuShaderBundles",
    "capabilities",
    "openGui",
    "pumpEvents",
    "closeGui",
    "isGuiOpen",
];

/// Library version used by `@wae/open-cut` to verify the native binary.
#[function]
fn version(ctx: CallContext) -> Result<JsValue> {
    ctx.env().string(env!("CARGO_PKG_VERSION"))
}

/// Product brand marker. The loader refuses a sidecar that reports a different
/// brand, so OpenCut can never load an OpenMV binary and vice versa.
#[function]
fn brand(ctx: CallContext) -> Result<JsValue> {
    ctx.env().string(BRAND)
}

/// ABI revision and the entry names this addon registers. The loader compares
/// the reported revision and presence of every listed name before first use.
#[function]
fn entries(ctx: CallContext) -> Result<JsValue> {
    let mut manifest = film_host::identity_manifest(BRAND);
    manifest["localEntries"] = json!(LOCAL_ENTRIES);
    json_to_js(ctx.env(), &manifest)
}

/// Build provenance of this binary: crate version and source revision.
///
/// `sourceRev` is the commit the addon was compiled from (`unknown` when the
/// build ran outside a checkout) and `dirty` says whether that tree had
/// uncommitted changes. The upstream `media` revision is pinned in
/// `Cargo.lock`, not guessed here.
#[function]
fn build(ctx: CallContext) -> Result<JsValue> {
    json_to_js(
        ctx.env(),
        &json!({
            "version": env!("CARGO_PKG_VERSION"),
            "brand": BRAND,
            "sourceRev": env!("OPEN_CUT_SOURCE_REV"),
            "dirty": env!("OPEN_CUT_SOURCE_DIRTY") == "true",
            "mediaRev": env!("OPEN_CUT_MEDIA_REV"),
            "mediaSource": env!("OPEN_CUT_MEDIA_SOURCE"),
            "profile": if cfg!(debug_assertions) { "debug" } else { "release" },
            "abiRevision": film_host::ABI_REVISION,
        }),
    )
}

/// GPU adapter availability and identity, independent of export options.
#[function(js_name = "gpuStatus")]
fn gpu_status(ctx: CallContext) -> Result<JsValue> {
    let info = media::gpu_compositor::probe_gpu();
    json_to_js(
        ctx.env(),
        &json!({
            "status": match info.status {
                media::gpu_compositor::GpuStatus::Available => "available",
                media::gpu_compositor::GpuStatus::Unavailable => "unavailable",
                media::gpu_compositor::GpuStatus::Disabled => "disabled",
            },
            "preferred": match info.preferred {
                media::gpu_compositor::CompositorKind::Gpu => "gpu",
                media::gpu_compositor::CompositorKind::Cpu => "cpu",
            },
            "adapterName": info.adapter_name,
            "backend": info.backend,
            "deviceType": info.device_type,
            "message": info.message,
        }),
    )
}

/// WGSL bundles for every GPU compositor operator, with their binding
/// manifests, as a JSON string.
///
/// Returns an array of `{ name, wgsl, manifest }`. `wgsl` is the compute
/// source the Web/WASM path dispatches; `manifest` is the binding contract
/// (`abi_version`, `workgroup`, `bindings`, `min_binding_sizes`,
/// `field_offsets`, `param_bytes`, `program_hash`). The bundles are emitted
/// from the same UCF kernels the D3D12 compositor dispatches, so a host can
/// check the two paths agree without re-deriving the shaders.
#[function(js_name = "gpuShaderBundles")]
fn gpu_shader_bundles(ctx: CallContext) -> Result<JsValue> {
    let bundles = media::shader_bundles().map_err(|error| Error::new(format!("shader_bundles: {error}")))?;
    let bundles: Vec<serde_json::Value> = bundles
        .iter()
        .map(|bundle| {
            let manifest = &bundle.manifest;
            json!({
                "name": bundle.name,
                "wgsl": bundle.wgsl,
                "manifest": {
                    "abi_version": manifest.abi_version,
                    "workgroup": manifest.workgroup,
                    "bindings": manifest
                        .bindings
                        .iter()
                        .map(|binding| json!({
                            "resource": binding.resource,
                            "class": binding.class,
                            "index": binding.index,
                        }))
                        .collect::<Vec<_>>(),
                    "min_binding_sizes": manifest
                        .min_binding_sizes
                        .iter()
                        .map(|size| json!({
                            "resource": size.resource,
                            "element_bytes": size.element_bytes,
                            "min_elements_static": size.min_elements_static,
                            "count_dependent": size.count_dependent,
                        }))
                        .collect::<Vec<_>>(),
                    "field_offsets": manifest
                        .field_offsets
                        .iter()
                        .map(|field| json!({
                            "name": field.name,
                            "byte_offset": field.byte_offset,
                        }))
                        .collect::<Vec<_>>(),
                    "param_bytes": manifest.param_bytes,
                    "program_hash": manifest.program_hash,
                },
            })
        })
        .collect();
    let text = serde_json::to_string(&bundles).map_err(|error| Error::new(format!("encode shader bundles: {error}")))?;
    ctx.env().string(&text)
}

/// Project snapshot kept for the GUI host. The window stays open across IPC
/// calls, so the loaded project and the staged UI directory live here instead
/// of being resent per request.
struct GuiState {
    content_dir: std::path::PathBuf,
    cache_dir: Option<std::path::PathBuf>,
    project: String,
    session: serde_json::Value,
}

static GUI_STATE: std::sync::OnceLock<std::sync::Mutex<Option<GuiState>>> = std::sync::OnceLock::new();

fn gui_state() -> &'static std::sync::Mutex<Option<GuiState>> {
    GUI_STATE.get_or_init(|| std::sync::Mutex::new(None))
}

thread_local! {
    static GUI_HOST: std::cell::RefCell<Option<wae::webview::WebViewHost>> = const { std::cell::RefCell::new(None) };
}

struct GuiIpc;

impl wae::webview::IpcHandler for GuiIpc {
    fn on_ipc(&mut self, message: &str, sink: &wae::webview::IpcSink) -> wae::webview::IpcOutcome {
        use wae::webview::IpcOutcome;
        let request: serde_json::Value = match serde_json::from_str(message) {
            Ok(request) => request,
            Err(error) => return IpcOutcome::ReplyToPage(error_json("ipc_invalid", &error.to_string())),
        };
        let kind = request.get("type").and_then(|kind| kind.as_str()).unwrap_or_default();
        match kind {
            "session" => match gui_state().lock() {
                Ok(state) => match state.as_ref() {
                    Some(state) => IpcOutcome::ReplyToPage(ok_json(&state.session)),
                    None => IpcOutcome::ReplyToPage(error_json("gui_not_ready", "no project is loaded")),
                },
                Err(_) => IpcOutcome::ReplyToPage(error_json("gui_state_poisoned", "project state is unavailable")),
            },
            "preview.range" => IpcOutcome::ReplyToPage(self.preview_range(&request, sink)),
            "preview.audio" => IpcOutcome::ReplyToPage(self.preview_audio(&request)),
            "close" => IpcOutcome::CloseWindow,
            _ => IpcOutcome::ReplyToPage(error_json(
                "ipc_unknown_type",
                &format!("unknown message type `{kind}`"),
            )),
        }
    }
}

impl GuiIpc {
    fn preview_audio(&self, request: &serde_json::Value) -> String {
        let id = request["id"].as_u64();
        let failed = |message: &str| json!({ "type": "audio", "id": id, "error": message }).to_string();
        let frame = |key: &str| request[key].as_u64().and_then(|n| u32::try_from(n).ok());
        let (Some(_), Some(start), Some(end)) = (id, frame("startFrame"), frame("endFrame")) else {
            return failed("invalid audio preview interval");
        };
        let selection = match serde_json::from_value(request["selection"].clone()) {
            Ok(value) => value,
            Err(error) => return failed(&format!("invalid audio selection: {error}")),
        };
        let (project, content_dir) = match gui_state().lock() {
            Ok(state) => match state.as_ref() {
                Some(state) => (state.project.clone(), state.content_dir.clone()),
                None => return failed("no project is loaded"),
            },
            Err(_) => return failed("project state is unavailable"),
        };
        // Rotate two files so a pending audition never rewrites the one
        // currently playing. The UI supplies no filesystem paths.
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let serial = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let name = format!("previews/audio-{}-{}.wav", std::process::id(), serial % 2);
        let options = RenderOptions { range: Some(FrameRange { start, end }), ..Default::default() };
        match media::render::audition_audio(&project, &content_dir.join(&name), &options, &selection) {
            Ok(report) => json!({
                "type": "audio", "id": id, "report": report,
                "url": format!("{name}?take={serial}"),
            }).to_string(),
            Err(error) => failed(&error.to_string()),
        }
    }

    fn preview_range(&self, request: &serde_json::Value, sink: &wae::webview::IpcSink) -> String {
        let start = request.get("startFrame").and_then(|value| value.as_u64());
        let end = request.get("endFrame").and_then(|value| value.as_u64());
        let (Some(start), Some(end)) = (start, end) else {
            return error_json("ipc_invalid", "preview.range requires startFrame and endFrame");
        };
        let (start, end) = match (u32::try_from(start), u32::try_from(end)) {
            (Ok(start), Ok(end)) => (start, end),
            _ => return error_json("ipc_invalid", "preview.range frames must fit in u32"),
        };
        let scale = request.get("scale").and_then(|value| value.as_f64()).map(|value| value as f32);
        let (project, content_dir, cache_dir) = match gui_state().lock() {
            Ok(state) => match state.as_ref() {
                Some(state) => (state.project.clone(), state.content_dir.clone(), state.cache_dir.clone()),
                None => return error_json("gui_not_ready", "no project is loaded"),
            },
            Err(_) => return error_json("gui_state_poisoned", "project state is unavailable"),
        };
        let previews = content_dir.join("previews");
        if let Err(error) = std::fs::create_dir_all(&previews) {
            return error_json("preview_io", &format!("cannot create preview directory: {error}"));
        }
        let name = format!("preview-{start}-{end}.mp4");
        let out = previews.join(&name);
        let stats = render_range_cached(
            &project,
            &out,
            FrameRange { start, end },
            scale,
            cache_dir.as_deref(),
            &mut |done, total| {
                if done % 10 == 0 || done == total {
                    let _ = sink.post(&json!({ "type": "progress", "done": done, "total": total }).to_string());
                }
            },
        );
        match stats {
            Ok((data, _)) => {
                let mut data = data;
                let key = data["cacheKey"].as_str().unwrap_or("0").to_owned();
                data["url"] = json!(format!("previews/{name}?k={key}"));
                ok_json(&data)
            }
            Err(error) => error_json("preview_failed", &format!("{error}")),
        }
    }
}

fn ok_json(data: &serde_json::Value) -> String {
    json!({ "ok": true, "data": data }).to_string()
}

fn error_json(code: &str, message: &str) -> String {
    json!({ "ok": false, "error": { "code": code, "message": message } }).to_string()
}

/// Open the review workbench window for an already loaded project.
///
/// Argument: `{ contentDir, title?, project, session }`. `project` and
/// `session` are JSON strings: the project drives preview renders and the
/// session is what the page reads on mount. Opening twice focuses the existing
/// window instead of replacing it.
#[function(js_name = "openGui")]
fn open_gui(ctx: CallContext) -> Result<JsValue> {
    let arg = ctx
        .args()
        .first()
        .copied()
        .ok_or_else(|| Error::new("openGui requires an options object"))?;
    if is_gui_alive() {
        return json_to_js(ctx.env(), &json!({ "opened": false, "reason": "gui_already_open" }));
    }
    let content_dir = arg.get_named("contentDir")?.as_string()?;
    let cache_dir = optional_string(arg, "cacheDir")?.map(std::path::PathBuf::from);
    let project = arg.get_named("project")?.as_string()?;
    let session = arg.get_named("session")?.as_string()?;
    let title = optional_string(arg, "title")?.unwrap_or_else(|| "OpenCut".to_owned());
    let session: serde_json::Value = serde_json::from_str(&session)
        .map_err(|error| Error::new(format!("invalid_input: session json: {error}")))?;
    {
        let mut state = gui_state()
            .lock()
            .map_err(|_| Error::new("gui_state_poisoned: project state is unavailable"))?;
        *state = Some(GuiState {
            content_dir: std::path::PathBuf::from(&content_dir),
            cache_dir,
            project,
            session,
        });
    }
    let mut options = wae::webview::OpenOptions::from_content_dir(&content_dir, &title);
    options.width = 1440;
    options.height = 900;
    let host = wae::webview::open(options, Box::new(GuiIpc))
        .map_err(|error| Error::new(format!("gui_open_failed: {error}")))?;
    GUI_HOST.with(|slot| *slot.borrow_mut() = Some(host));
    json_to_js(ctx.env(), &json!({ "opened": true, "title": title }))
}

/// Pump one batch of GUI events. Returns `false` once the window is gone.
#[function(js_name = "pumpEvents")]
fn pump_events(ctx: CallContext) -> Result<JsValue> {
    let alive = GUI_HOST.with(|slot| match slot.borrow_mut().as_mut() {
        Some(host) => host.pump(),
        None => false,
    });
    ctx.env().boolean(alive)
}

/// Close the GUI window if one is open.
#[function(js_name = "closeGui")]
fn close_gui(ctx: CallContext) -> Result<JsValue> {
    GUI_HOST.with(|slot| {
        if let Some(mut host) = slot.borrow_mut().take() {
            let _ = host.close();
        }
    });
    Ok(ctx.env().null()?)
}

/// Whether a GUI window is currently open.
#[function(js_name = "isGuiOpen")]
fn is_gui_open(ctx: CallContext) -> Result<JsValue> {
    ctx.env().boolean(is_gui_alive())
}

/// What this host can actually do: build provenance, codecs, GPU, GUI and
/// fonts.
///
/// This is the single probe a host or workbench needs before offering a
/// control: a `false` here means the matching entry point will refuse, not
/// that it will silently produce an empty artifact. The feature list names
/// authoring surfaces this binary carries; it is compile-time truth, not a
/// promise about a particular project.
#[function(js_name = "capabilities")]
fn capabilities(ctx: CallContext) -> Result<JsValue> {
    let facts = film_host::common_codec_gpu();
    let mut entries: Vec<&str> = film_host::SHARED_ENTRIES.to_vec();
    entries.extend_from_slice(LOCAL_ENTRIES);
    json_to_js(
        ctx.env(),
        &json!({
            "version": env!("CARGO_PKG_VERSION"),
            "brand": BRAND,
            "sourceRev": env!("OPEN_CUT_SOURCE_REV"),
            "dirty": env!("OPEN_CUT_SOURCE_DIRTY") == "true",
            "mediaRev": env!("OPEN_CUT_MEDIA_REV"),
            "profile": if cfg!(debug_assertions) { "debug" } else { "release" },
            "abiRevision": film_host::ABI_REVISION,
            "entries": entries,
            "platform": std::env::consts::OS,
            "arch": std::env::consts::ARCH,
            "codec": facts["codec"].clone(),
            "gpu": facts["gpu"].clone(),
            "gui": cfg!(windows),
            "fonts": "system",
            "features": {
                "production": true,
                "subtitles": true,
                "storyboard": true,
                "timeline": true,
                "audioAudition": true,
                "previewRange": true,
                "deliveryInspect": true,
                "archive": true,
            },
        }),
    )
}

fn is_gui_alive() -> bool {
    GUI_HOST.with(|slot| slot.borrow_mut().as_mut().is_some_and(|host| host.is_alive()))
}

film_host::register_film_module![
    version,
    brand,
    entries,
    build,
    gpu_status,
    gpu_shader_bundles,
    capabilities,
    open_gui,
    pump_events,
    close_gui,
    is_gui_open
];
