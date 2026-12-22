mod audio;
pub mod cartridge;
pub mod display;
pub mod editor;
pub mod effects;
mod font;
pub mod gpu;
pub mod model;
pub mod physics;
#[cfg(not(target_arch = "wasm32"))]
pub mod project;
pub mod script;
mod snake;
pub mod tracker;
#[cfg(not(target_arch = "wasm32"))]
pub mod update;
#[cfg(target_arch = "wasm32")]
mod web;
