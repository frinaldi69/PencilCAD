//! The window: eframe's own loop on winit's UIKit window, with the 3D view set up as the desktop
//! app does (`apps/solidcraft/src/lib.rs`).

use eframe::egui_wgpu::{RenderState, WgpuSetup};
use solidcraft_engine::Session;
use solidcraft_ui_egui::starting::{Poll, Worker};
use solidcraft_ui_egui::{Services, SolveApp, WgpuBuilt, fonts, gpu, prefs};

use crate::{container, edges, hover::Hover, keyboard::Keyboard, paths, pickers, winit_pointers::WinitPointers};

/// The scene's depth and stencil buffers, as on the desktop.
const DEPTH_BITS: u8 = 24;
const STENCIL_BITS: u8 = 8;

struct App {
    solve: SolveApp,
    pointers: WinitPointers,
    /// Follows a Pencil held over the screen, from the first frame with a window.
    hover: Option<Hover>,
    keyboard: Option<Keyboard>,
    status_bar: edges::StatusBar,
    /// The window's place for the content in the last frame.
    content: egui::Rect,
    ctx: egui::Context,
    /// Passes still to be written in the window's log.
    watched: u32,
    /// The 3D view's shader compile, running beside the start page: iOS ends an app whose launch
    /// keeps the main thread busy for long.
    pipelines: Option<(RenderState, Worker<WgpuBuilt>)>,
}

pub fn run() -> eframe::Result {
    // The command families that live in crates of their own, before the first command lookup.
    solidcraft_engine_app::install();
    // Before the settings are read: the recent designs in them are found and get their access back.
    container::follow();
    solidcraft_bookmarks::init(paths::settings().map(|dir| dir.join("bookmarks")));
    solidcraft_engine::io::set_source_commit(env!("SOLIDCRAFT_COMMIT"));
    solidcraft_ui_egui::help::set_build(env!("SOLIDCRAFT_SHORT_COMMIT"), env!("SOLIDCRAFT_BUILD_DATE"));
    solidcraft_engine::kernel::start();
    solidcraft_engine::kernel::rigor::follow_designs();
    solidcraft_ui_egui::i18n::install();
    solidcraft_look::install_tables();
    solidcraft_ui_egui::workspace::install_tabs();
    solidcraft_ui_egui::navigation_slots::install();

    let mut options = eframe::NativeOptions {
        // The scene has its own depth and anti-aliasing; the interface's pass has neither.
        depth_buffer: 0,
        stencil_buffer: 0,
        multisampling: 1,
        persistence_path: paths::settings().map(|dir| dir.join("app.ron")),
        persist_window: false,
        system_font_fallback: false,
        ..Default::default()
    };
    if let WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup {
        setup.instance_descriptor.backends = eframe::wgpu::Backends::METAL;
        let base = setup.device_descriptor.clone();
        setup.device_descriptor = std::sync::Arc::new(move |adapter| solidcraft_viewport_gpu::window_device_request(adapter, base(adapter)));
    }
    let usual = options.wgpu_options.on_surface_status.clone();
    options.wgpu_options.on_surface_status = std::sync::Arc::new(move |status| {
        window_log(&format!("  no texture to draw on: {status:?}"));
        usual(status)
    });
    eframe::run_native("PencilCAD", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}

/// The file dialogs. What is left out needs another program or a desktop: the updater, agents'
/// processes, slicers, "show in folder".
fn services() -> Services {
    Services {
        pick_open: Some(Box::new(|_| {
            let picked = pickers::open(false);
            Box::pin(async move { picked.await.into_iter().next() })
        })),
        pick_open_many: Some(Box::new(|_| Box::pin(pickers::open(true)))),
        pick_file: Some(Box::new(|_, _| {
            let picked = pickers::open(false);
            Box::pin(async move { picked.await.into_iter().next() })
        })),
        pick_files: Some(Box::new(|_, _| Box::pin(pickers::open(true)))),
        pick_folder: Some(Box::new(|_| {
            let picked = pickers::folder();
            Box::pin(async move { picked.await.into_iter().next() })
        })),
        pick_save: Some(Box::new(|name, exts| Box::pin(pickers::save(name, exts)))),
        ..Default::default()
    }
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = cc.egui_ctx.clone();
        // One UIKit window: what the desktop opens in windows of its own stays inside it.
        ctx.set_embed_viewports(true);
        solidcraft_ui_egui::install_logic_input_guard(&ctx);
        fonts::setup_bundled_fonts(&ctx);
        fonts::load_system_fonts_in_background(&ctx);
        fonts::add_system_font_fallback(&ctx);

        let mut solve = SolveApp::new(Session::default(), services());
        solve.apply_off_thread = Some(solidcraft_ui_egui::dialogs::APPLY_AT_ONCE);
        if let Some(stored) = cc.storage.and_then(|s| prefs::stored(|k| s.get_string(k))) {
            solve.load_prefs(&stored);
        }
        solve.tablet = Some(Default::default());
        // The Pencil's touches say that they are, so its settings apply.
        solve.desktop_pen_reader = true;
        // Fingers move the view on a tablet, until the person says otherwise.
        if !solve.preferences.touchscreen_navigation_set_by_user {
            solve.preferences.touchscreen_navigation = true;
        }
        let pipelines = cc.wgpu_render_state.as_ref().and_then(|rs| start_pipelines(&mut solve, rs, &ctx));
        prefs::apply_new_design(&mut solve);
        // Files named when the app starts, as on the desktop. Only a simulator can name them
        // (`xcode/try-simulator.sh`): iOS starts an app without arguments, and Xcode adds its own.
        let files: Vec<String> =
            std::env::args_os().skip(1).filter_map(|file| file.into_string().ok()).filter(|file| std::path::Path::new(file).is_file()).collect();
        if solve.preferences.home_on_launch(!files.is_empty(), false, false) {
            let revision = solve.session.revision;
            solve.home.show(revision);
        }
        for file in &files {
            solve.open_path_async(file);
        }
        // iOS ends a suspended app without telling it: the copies follow every change.
        if let Some(dir) = solidcraft_engine::recovery::default_dir() {
            solidcraft_ui_egui::recovery_ui::start(&mut solve, &dir, std::time::Duration::MAX);
            prefs::set_autosave(&mut solve);
            if let Some(autosave) = solve.autosave.as_mut() {
                autosave.keep_current = true;
            }
        }
        Self {
            solve,
            pointers: WinitPointers::default(),
            hover: None,
            keyboard: Keyboard::listen(&ctx),
            status_bar: Default::default(),
            content: egui::Rect::NOTHING,
            ctx,
            watched: 0,
            pipelines,
        }
    }

    /// The compiled 3D view goes in use the frame after it is done.
    fn poll_pipelines(&mut self) {
        let Some((rs, job)) = self.pipelines.take() else { return };
        match job.poll() {
            Poll::Running => self.pipelines = Some((rs, job)),
            Poll::Done(built) => self.solve.adopt_wgpu(&rs, built),
            Poll::Failed => {
                self.solve.gpu_unavailable();
                solidcraft_engine::capture::coming(false);
            }
        }
    }
}

/// Start compiling the 3D view's shaders, on a thread of their own where the system gives one.
fn start_pipelines(app: &mut SolveApp, rs: &RenderState, ctx: &egui::Context) -> Option<(RenderState, Worker<WgpuBuilt>)> {
    gpu::log_window_errors(rs);
    gpu::watch_window(rs, 1);
    let info = rs.adapter.get_info();
    let depth = eframe::egui_wgpu::depth_format_from_bits(DEPTH_BITS, STENCIL_BITS);
    let supported = gpu::supported_msaa_samples(&rs.adapter, &rs.device, rs.target_format, depth);
    let samples = gpu::scene_samples(info.backend, app.preferences.msaa, &supported);
    app.msaa_supported = supported;
    solidcraft_engine::note!("PencilCAD graphics: {:?}, {} ({:?}), MSAA {samples}x", info.backend, info.name, info.device_type);

    let gpu_meshing = !app.cpu_meshing;
    let build = move |rs: &RenderState| {
        let built = SolveApp::build_wgpu_split(rs, DEPTH_BITS, STENCIL_BITS, samples, gpu_meshing);
        gpu::install_picture_renderer(rs);
        built
    };
    solidcraft_engine::capture::coming(true);
    app.viewport.gpu_preparing = true;
    let shared = rs.clone();
    match Worker::spawn("viewport pipelines", ctx.clone(), move || build(&shared)) {
        Ok(job) => Some((rs.clone(), job)),
        Err(e) => {
            log::warn!("viewport pipelines: no thread for them ({e}); compiling on the window's thread");
            app.adopt_wgpu(rs, build(rs));
            None
        }
    }
}

/// For finding out why the interface may stay stretched after a turn. To be taken out again.
fn window_log(line: &str) {
    use std::io::Write as _;
    let Some(dir) = paths::settings() else { return };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_millis());
    let second = now / 1000 % 86400;
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("window.log")) {
        let _ = writeln!(file, "{:02}:{:02}:{:02}.{:03} {line}", second / 3600, second / 60 % 60, second % 60, now % 1000);
    }
}

/// The view's Metal layer: its place, and the size of its pictures.
#[allow(unsafe_code)]
fn metal_layer() -> Option<String> {
    use objc2::{MainThreadMarker, msg_send, rc::Retained, runtime::AnyObject};
    use objc2_core_foundation::{CGRect, CGSize};
    let view = pickers::root(MainThreadMarker::new()?)?.view()?;
    // SAFETY: plain properties of a live view's layers, on the main thread, with their own types.
    unsafe {
        let layer: Retained<AnyObject> = msg_send![&view, layer];
        let below: Option<Retained<objc2_foundation::NSArray<AnyObject>>> = msg_send![&layer, sublayers];
        let metal = below?.iter().find(|layer| layer.class().name().to_bytes() == b"RawWindowMetalLayer")?;
        let place: CGRect = msg_send![&metal, frame];
        let pictures: CGSize = msg_send![&metal, drawableSize];
        Some(format!("{place:?}, pictures of {pictures:?}"))
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if self.watched > 0 {
            window_log(&format!("  a pass begins; the last one took {:?} s", frame.info().cpu_usage));
        }
        self.poll_pipelines();
        self.solve.logic(ctx);
    }

    fn repaint_on_window_event(&mut self, event: &winit::event::WindowEvent) -> Option<bool> {
        if matches!(event, winit::event::WindowEvent::Resized(_) | winit::event::WindowEvent::Occluded(_) | winit::event::WindowEvent::Focused(_)) {
            window_log(&format!("{event:?}"));
            self.watched = 8;
        }
        self.pointers.note(event, self.ctx.pixels_per_point());
        None
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        if self.hover.is_none() {
            self.hover = Hover::listen(ctx);
        }
        if let Some(change) = self.hover.as_ref().and_then(Hover::change) {
            self.pointers.hover(change.map(|over| (over.at / ctx.zoom_factor(), Some(over.altitude))));
        }
        let frame = self.pointers.take(ctx.pixels_per_point());
        self.solve.tablet_input_hook(ctx, raw, &frame);
        solidcraft_ui_egui::window_chrome::collapse_pointer_motion(ctx, raw);
        // The file dialog may have kept a release.
        solidcraft_ui_egui::window_chrome::release_stale_input(ctx, raw);
        self.solve.raw_input_hook_with_input(ctx, raw, frame);
    }

    /// The app inside the safe area; the application bar's colour runs under the status bar and the
    /// home indicator.
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        solidcraft_ui_egui::view_windows::prepare(&mut self.solve, ui.ctx());
        let content = ui.ctx().content_rect();
        if self.watched > 0 {
            self.watched -= 1;
            let window = frame.winit_window().map(|window| (window.outer_size(), window.inner_size()));
            window_log(&format!("  drawn over {:?}, the window is {window:?}, the layer is {:?}", ui.ctx().viewport_rect(), metal_layer()));
        }
        let bar = solidcraft_theme::Tokens::get().app_bar;
        ui.painter().rect_filled(ui.max_rect(), 0.0, bar);
        if let Some(window) = frame.winit_window() {
            self.status_bar.on(bar, window);
        }
        let room = edges::window_buttons() as f32 / ui.ctx().zoom_factor();
        if std::mem::replace(&mut self.solve.window_buttons_room, room) != room {
            solidcraft_engine::note!("PencilCAD window: its buttons take {room} points of the application bar");
        }
        // A window that has just got its size may get its buttons a moment later.
        if std::mem::replace(&mut self.content, content) != content {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
        }
        ui.scope_builder(egui::UiBuilder::new().max_rect(content), |ui| self.solve.ui(ui));
        solidcraft_ui_egui::view_windows::show(&mut self.solve, ui.ctx(), frame.wgpu_render_state());
        self.solve.retain_view_pictures(frame.wgpu_render_state());
        if let Some(keyboard) = self.keyboard.as_mut() {
            keyboard.after_frame(ui.ctx());
        }
    }

    /// Every half minute and when the app leaves the screen (eframe saves on `suspended`).
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        match self.solve.try_prefs() {
            Ok(prefs) => storage.set_string(prefs::STORAGE_KEY, prefs),
            Err(reason) => log::warn!("settings were not written: {reason}"),
        }
    }
}
