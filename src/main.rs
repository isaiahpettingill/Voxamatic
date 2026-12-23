#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
use egui::ViewportId;
use std::{
    num::NonZeroU32,
    sync::Arc,
    time::{Duration, Instant},
};
use voxamatic::editor::Studio;
use voxamatic::{model::Scene, script::Game};
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowId},
};

fn mask(code: KeyCode) -> i32 {
    use KeyCode::*;
    [
        KeyW, KeyA, KeyS, KeyD, KeyI, KeyJ, KeyK, KeyL, ShiftLeft, Space, Enter, AltRight, ArrowUp,
        ArrowLeft, ArrowDown, ArrowRight,
    ]
    .iter()
    .position(|&k| code == k)
    .map_or(0, |i| 1 << i)
}
struct Desktop {
    gui: egui_winit::State,
    painter: egui_wgpu::winit::Painter,
    window: Arc<Window>,
}
impl Desktop {
    fn open(events: &ActiveEventLoop) -> Self {
        let attr = Window::default_attributes()
            .with_title("Voxamatic   /   Studio")
            .with_inner_size(winit::dpi::LogicalSize::new(1220, 780));
        let window = Arc::new(events.create_window(attr).unwrap());
        let ctx = egui::Context::default();
        let gui = egui_winit::State::new(
            ctx.clone(),
            ViewportId::ROOT,
            &*window,
            Some(window.scale_factor() as f32),
            window.theme(),
            None,
        );
        let mut painter = pollster::block_on(egui_wgpu::winit::Painter::new(
            ctx,
            Default::default(),
            1,
            Some(wgpu::TextureFormat::Depth24Plus),
            false,
            false,
        ));
        pollster::block_on(painter.set_window(ViewportId::ROOT, Some(window.clone()))).unwrap();
        voxamatic::gpu::setup(&painter.render_state().unwrap());
        Self {
            gui,
            painter,
            window,
        }
    }
}
struct App {
    desktop: Option<Desktop>,
    studio: Studio,
    next: Instant,
    smoke: bool,
    held: i32,
}
impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.desktop.is_none() {
            self.desktop = Some(Desktop::open(event_loop));
        }
    }
    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        if let Some(d) = &self.desktop {
            let now = Instant::now();
            if now >= self.next {
                d.window.request_redraw();
                self.next =
                    now + Duration::from_millis(if self.studio.playing() { 16 } else { 50 });
            }
            events.set_control_flow(ControlFlow::WaitUntil(self.next));
        }
    }
    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if self.studio.quit {
            events.exit();
            return;
        }
        let Some(d) = &mut self.desktop else { return };
        if d.gui.on_window_event(&d.window, &event).repaint {
            d.window.request_redraw();
        }
        match event {
            WindowEvent::DroppedFile(path) => {
                let result = (|| -> anyhow::Result<()> {
                    anyhow::ensure!(path.metadata()?.len() <= 4 << 20, "Model exceeds 4 MiB");
                    self.studio.import_model(
                        &std::fs::read(&path)?,
                        path.file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("Imported"),
                    )
                })();
                if let Err(e) = result {
                    self.studio.status = e.to_string();
                }
                d.window.request_redraw();
            }
            WindowEvent::CloseRequested => self.studio.request_close(),
            WindowEvent::Resized(size) => {
                if let (Some(w), Some(h)) =
                    (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
                {
                    d.painter.on_window_resized(ViewportId::ROOT, w, h)
                }
            }
            WindowEvent::Focused(false) => {
                self.held = 0;
                self.studio.keys = 0;
                self.studio.edges = 0;
                self.studio.send_input();
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(k) = event.physical_key {
                    if k == KeyCode::Escape {
                        self.studio.stop();
                    }
                    let bit = mask(k);
                    if bit != 0 && !event.repeat {
                        if event.state.is_pressed() {
                            self.held |= bit;
                        } else {
                            self.held &= !bit;
                        }
                        // Fold the four arrow aliases only after tracking physical releases.
                        let keys = (self.held & 0xfff) | (self.held >> 12);
                        self.studio.edges |= keys & !self.studio.keys;
                        self.studio.keys = keys;
                        self.studio.send_input();
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                if d.window.inner_size().width == 0 || d.window.inner_size().height == 0 {
                    return;
                }
                let input = d.gui.take_egui_input(&d.window);
                let ctx = d.gui.egui_ctx().clone();
                let out = ctx.run(input, |ctx| self.studio.ui(ctx));
                d.gui.handle_platform_output(&d.window, out.platform_output);
                let shapes = ctx.tessellate(out.shapes, out.pixels_per_point);
                d.painter.paint_and_update_textures(
                    ViewportId::ROOT,
                    out.pixels_per_point,
                    [0.1, 0.12, 0.17, 1.],
                    &shapes,
                    &out.textures_delta,
                    vec![],
                );
                if self.studio.playing() {
                    d.window.request_redraw();
                }
                if self.smoke {
                    events.exit()
                }
            }
            _ => {}
        }
    }
}
fn main() -> anyhow::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|v| v == "--check") {
        let mut game = Game::new(
            &Scene::sample(),
            &std::fs::read(args.get(1).map_or("game.wasm", String::as_str))?,
        )?;
        for i in 0..120 {
            game.step(if i == 5 { 64 } else { 0 }, 0)?;
        }
        println!(
            "{} ticks, {} bodies",
            game.world().tick,
            game.world().entities.len()
        );
        return Ok(());
    }

    use std::path::PathBuf;
    use voxamatic::{cartridge::Cartridge, project::Project};
    let mut args = args.iter().map(String::as_str);
    let first = args.next();
    let mut studio = match first {
        Some("new") => {
            let path = args
                .next()
                .ok_or_else(|| anyhow::anyhow!("new DIRECTORY [assemblyscript|c|rust]"))?;
            Project::create(path.as_ref(), args.next().unwrap_or("assemblyscript"))?;
            return Ok(());
        }
        Some("build") => return Project::load(args.next().unwrap_or(".").as_ref())?.build(),
        Some("pack") => {
            let p = Project::load(args.next().unwrap_or(".").as_ref())?;
            println!("{}", p.pack(&p.scene()?)?.display());
            return Ok(());
        }
        Some("--smoke") => Studio::from_scene(Scene::snake())?,
        Some(f) if f.ends_with(".vxproject") => Studio::portable(f.as_ref())?,
        Some(f) if f.ends_with(".vxgame") => {
            let mut s = Studio::cartridge(Cartridge::open(f.as_ref())?)?;
            s.set_export_path(PathBuf::from(f).with_extension("edited.vxgame"));
            s
        }
        other => {
            let root = if let Some(path) = other {
                let p = PathBuf::from(path);
                if p.ends_with("manifest.json") {
                    p.parent().unwrap().to_owned()
                } else {
                    p
                }
            } else if std::path::Path::new("manifest.json").is_file() {
                PathBuf::from(".")
            } else {
                let home = std::env::var_os("USERPROFILE")
                    .or_else(|| std::env::var_os("HOME"))
                    .ok_or_else(|| anyhow::anyhow!("Missing home directory"))?;
                let root = PathBuf::from(home).join("Voxamatic").join("Snake");
                if !root.exists() {
                    Project::create(&root, "assemblyscript")?;
                }
                root
            };
            Studio::project(Project::load(&root)?)?
        }
    };
    if option_env!("VOXAMATIC_VERSION").is_some() && first != Some("--smoke") {
        studio.updater.check();
    }
    if first == Some("--smoke") {
        studio.status = "Testing first frame".into();
    }
    let mut app = App {
        desktop: None,
        studio,
        next: Instant::now(),
        held: 0,
        smoke: first == Some("--smoke"),
    };
    EventLoop::new()?.run_app(&mut app)?;
    Ok(())
}
