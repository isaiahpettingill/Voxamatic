#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
use glutin::{
    config::ConfigTemplateBuilder,
    context::{ContextAttributesBuilder, PossiblyCurrentContext},
    display::GetGlDisplay,
    prelude::*,
    surface::{Surface, SwapInterval, WindowSurface},
};
use glutin_winit::{DisplayBuilder, GlWindow};
use std::{
    ffi::CString,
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
    raw_window_handle::HasWindowHandle,
    window::{Window, WindowId},
};

fn mask(code: KeyCode) -> i32 {
    use KeyCode::*;
    [
        KeyW, KeyA, KeyS, KeyD, KeyI, KeyJ, KeyK, KeyL, ShiftLeft, Space, Enter, AltRight,
    ]
    .iter()
    .position(|&k| code == k)
    .map_or(0, |i| 1 << i)
}
struct Desktop {
    gui: egui_glow::EguiGlow,
    context: PossiblyCurrentContext,
    surface: Surface<WindowSurface>,
    window: Window,
}
impl Desktop {
    fn open(events: &ActiveEventLoop) -> Self {
        let attr = Window::default_attributes()
            .with_title("Voxamatic   /   Studio")
            .with_inner_size(winit::dpi::LogicalSize::new(1220, 780));
        let (window, config) = DisplayBuilder::new()
            .with_window_attributes(Some(attr))
            .build(
                events,
                ConfigTemplateBuilder::new().with_depth_size(0),
                |mut c| c.next().expect("OpenGL config"),
            )
            .expect("OpenGL display");
        let window = window.unwrap();
        let display = config.display();
        let attrs =
            ContextAttributesBuilder::new().build(Some(window.window_handle().unwrap().as_raw()));
        let surface_attrs = window.build_surface_attributes(Default::default()).unwrap();
        // The owned window outlives its surface. All GL operations run on this thread.
        let (surface, context) = unsafe {
            (
                display
                    .create_window_surface(&config, &surface_attrs)
                    .unwrap(),
                display.create_context(&config, &attrs).unwrap(),
            )
        };
        let context = context.make_current(&surface).unwrap();
        let _ = surface.set_swap_interval(&context, SwapInterval::Wait(NonZeroU32::MIN));
        // Resolve symbols only after making this display's context current.
        let gl = unsafe {
            egui_glow::glow::Context::from_loader_function(|s| {
                display.get_proc_address(&CString::new(s).unwrap())
            })
        };
        let gui = egui_glow::EguiGlow::new(
            events,
            Arc::new(gl),
            None,
            Some(window.scale_factor() as f32),
            false,
        );
        Self {
            gui,
            window,
            surface,
            context,
        }
    }
}
impl Drop for Desktop {
    fn drop(&mut self) {
        self.gui.destroy();
    }
}
struct App {
    desktop: Option<Desktop>,
    studio: Studio,
    next: Instant,
    smoke: bool,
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
            WindowEvent::CloseRequested => self.studio.request_close(),
            WindowEvent::Resized(_) => d.window.resize_surface(&d.surface, &d.context),
            WindowEvent::Focused(false) => {
                self.studio.keys = 0;
                self.studio.edges = 0;
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(k) = event.physical_key {
                    if k == KeyCode::Escape {
                        self.studio.stop();
                    }
                    if event.state.is_pressed() {
                        self.studio.edges |= mask(k) & !self.studio.keys;
                        self.studio.keys |= mask(k)
                    } else {
                        self.studio.keys &= !mask(k)
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                if d.window.inner_size().width == 0 || d.window.inner_size().height == 0 {
                    return;
                }
                d.gui.run(&d.window, |ctx| self.studio.ui(ctx));
                d.gui.paint(&d.window);
                d.surface.swap_buffers(&d.context).expect("present frame");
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
                .ok_or_else(|| anyhow::anyhow!("new DIRECTORY [c|rust]"))?;
            let lang = args.next().unwrap_or("c");
            anyhow::ensure!(matches!(lang, "c" | "rust"), "Use c or rust");
            Project::create(path.as_ref(), lang == "rust")?;
            return Ok(());
        }
        Some("pack") => {
            let p = Project::load(args.next().unwrap_or(".").as_ref())?;
            println!("{}", p.pack(&p.scene()?)?.display());
            return Ok(());
        }
        Some("--smoke") => Studio::from_scene(Scene::sample())?,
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
                let root = PathBuf::from(home).join("Voxamatic").join("Pier");
                if !root.exists() {
                    Project::create(&root, false)?;
                }
                root
            };
            Studio::project(Project::load(&root)?)?
        }
    };
    if first == Some("--smoke") {
        studio.status = "Testing first frame".into();
    }
    let mut app = App {
        desktop: None,
        studio,
        next: Instant::now(),
        smoke: first == Some("--smoke"),
    };
    EventLoop::new()?.run_app(&mut app)?;
    Ok(())
}
