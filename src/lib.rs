pub mod cartridge;
pub mod display;
pub mod editor;
pub mod gpu;
pub mod model;
mod orchard;
pub mod physics;
#[cfg(not(target_arch = "wasm32"))]
pub mod project;
pub mod script;
#[cfg(not(target_arch = "wasm32"))]
pub mod update;
#[cfg(target_arch = "wasm32")]
mod web;
