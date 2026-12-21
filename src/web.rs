use crate::{cartridge::Cartridge, editor::Studio, model::Scene};
use std::cell::RefCell;
use wasm_bindgen::prelude::*;
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name=downloadVx)]
    pub fn download(bytes: &[u8]);
    #[wasm_bindgen(js_name=vxState)]
    fn state(playing: bool, dirty: bool, tick: u32);
}
#[derive(Default)]
struct Input {
    held: i32,
    edges: i32,
    stop: bool,
    cart: Option<Studio>,
}
thread_local! {static INPUT:RefCell<Input>=RefCell::default();}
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
            if std::mem::take(&mut v.stop) {
                self.stop();
            }
            self.keys = v.held;
            self.edges |= std::mem::take(&mut v.edges);
        });
        self.ui(ctx);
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
    eframe::WebRunner::new()
        .start(
            canvas,
            eframe::WebOptions {
                depth_buffer: 24,
                ..Default::default()
            },
            Box::new(|cc| {
                crate::gpu::setup(cc.wgpu_render_state.as_ref().unwrap());
                Ok(Box::new(Studio::from_scene(Scene::sample())?))
            }),
        )
        .await
}
