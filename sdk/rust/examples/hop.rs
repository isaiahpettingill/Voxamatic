#![cfg_attr(target_arch = "wasm32", no_std)]
#![cfg_attr(target_arch = "wasm32", no_main)]
#[cfg(not(target_arch = "wasm32"))]
fn main() {}
#[cfg(target_arch = "wasm32")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub extern "C" fn update() {
    use voxamatic_sdk::*;
    if pressed() & A != 0 {
        kick(1, 0, 40, 0);
    }
    camera(pos(1, 0), pos(1, 1) + 6, pos(1, 2));
}
