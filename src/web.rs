use crate::{cartridge::Cartridge, editor::Studio, model::Scene};
use std::cell::RefCell;
use wasm_bindgen::prelude::*;
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(catch,js_name=compileVx)]
    pub async fn compile(source: &str, sdk: &str) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name=downloadSource)]
    pub fn download_source(text: &str);
    #[wasm_bindgen(js_name=openVx)]
    pub fn open();
    #[wasm_bindgen(js_name=downloadModel)]
    pub fn download_model(bytes: &[u8], name: &str);
    #[wasm_bindgen(js_name=downloadVx)]
    pub fn download(bytes: &[u8]);
    #[wasm_bindgen(js_name=vxSaveDraft)]
    pub fn save_draft(bytes: &[u8], title: &str, manual: bool, icon: &[u8]);
    #[wasm_bindgen(js_name=vxDashboard)]
    pub fn dashboard();
    #[wasm_bindgen(js_name=vxWarn)]
    pub fn warn(message: &str);
    #[wasm_bindgen(js_name=vxTouch)]
    fn touch() -> bool;
    #[wasm_bindgen(js_name=vxState)]
    fn state(playing: bool, dirty: bool, tick: u32);
}
#[derive(Default)]
struct Input {
    held: i32,
    edges: i32,
    stop: bool,
    cart: Option<Studio>,
    model: Option<(Vec<u8>, String)>,
    source: Option<String>,
}
thread_local! {static INPUT:RefCell<Input>=RefCell::default();}
#[wasm_bindgen]
pub fn load_project(data: &[u8]) -> Result<(), JsValue> {
    let studio = Studio::read_project(data).map_err(|e| JsValue::from_str(&e.to_string()))?;
    INPUT.with_borrow_mut(|v| v.cart = Some(studio));
    Ok(())
}
#[wasm_bindgen]
pub fn new_project(kind: &str) -> Result<(), JsValue> {
    let studio = Studio::new_template(kind).map_err(|e| JsValue::from_str(&e.to_string()))?;
    INPUT.with_borrow_mut(|v| v.cart = Some(studio));
    Ok(())
}
#[wasm_bindgen]
pub fn load_asset(bytes: &[u8], name: &str) {
    INPUT.with_borrow_mut(|v| v.model = Some((bytes.to_vec(), name.to_owned())));
}
#[wasm_bindgen]
pub fn load_source(text: String) {
    INPUT.with_borrow_mut(|v| v.source = Some(text));
}
#[wasm_bindgen]
pub fn load_game(data: &[u8]) -> Result<(), JsValue> {
    let s = Cartridge::read(data)
        .and_then(Studio::cartridge)
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    INPUT.with_borrow_mut(|v| v.cart = Some(s));
    Ok(())
}
#[wasm_bindgen]
pub fn keys(held: i32, stop: bool) {
    INPUT.with_borrow_mut(|v| {
        v.edges |= held & !v.held;
        v.held = held;
        v.stop |= stop;
    });
}
impl eframe::App for Studio {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        INPUT.with_borrow_mut(|v| {
            if let Some(s) = v.cart.take() {
                *self = s;
            }
            if let Some((bytes, name)) = v.model.take() {
                if let Err(err) = self.import_model(&bytes, &name) {
                    warn(&err.to_string());
                }
            }
            if let Some(text) = v.source.take() {
                self.import_source(text);
            }
            if std::mem::take(&mut v.stop) {
                self.stop();
            }
            self.keys = v.held;
            self.edges |= std::mem::take(&mut v.edges);
        });
        self.set_touch(touch() || ctx.screen_rect().width() < 850.);
        self.ui(ctx);
        self.autosave(ctx);
        state(self.playing(), self.dirty(), self.tick());
        if self.playing() {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }
    }
}
#[wasm_bindgen]
pub async fn launch(canvas: web_sys::HtmlCanvasElement) -> Result<(), JsValue> {
    let mut options = eframe::WebOptions {
        depth_buffer: 24,
        ..Default::default()
    };
    if let egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup {
        // WebGL2 adapters may provide fewer attachments than wgpu's default of eight.
        setup.device_descriptor = std::sync::Arc::new(|adapter| {
            let limits = adapter.limits();
            wgpu::DeviceDescriptor {
                required_limits: wgpu::Limits {
                    max_color_attachments: 1,
                    max_texture_dimension_2d: limits.max_texture_dimension_2d.min(8192),
                    ..wgpu::Limits::downlevel_webgl2_defaults()
                },
                ..Default::default()
            }
        });
    }
    eframe::WebRunner::new()
        .start(
            canvas,
            options,
            Box::new(|cc| {
                crate::gpu::setup(cc.wgpu_render_state.as_ref().unwrap());
                Ok(Box::new(Studio::from_scene(Scene::snake())?))
            }),
        )
        .await
}
