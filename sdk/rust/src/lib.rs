#![no_std]
#[link(wasm_import_module = "env")]
extern "C" {
    fn vox(op: i32, a: i32, b: i32, c: i32, d: i32, e: i32) -> i32;
}
pub const UP: i32 = 1;
pub const LEFT: i32 = 2;
pub const DOWN: i32 = 4;
pub const RIGHT: i32 = 8;
pub const X: i32 = 16;
pub const Y: i32 = 32;
pub const A: i32 = 64;
pub const B: i32 = 128;
pub const L1: i32 = 256;
pub const R1: i32 = 512;
pub const START: i32 = 1024;
pub const SELECT: i32 = 2048;
pub fn held() -> i32 {
    unsafe { vox(0, 0, 0, 0, 0, 0) }
}
pub fn pressed() -> i32 {
    unsafe { vox(1, 0, 0, 0, 0, 0) }
}
pub fn ticks() -> i32 {
    unsafe { vox(2, 0, 0, 0, 0, 0) }
}
pub fn asset(id: i32) -> i32 {
    unsafe { vox(3, id, 0, 0, 0, 0) - 1 }
}
pub fn face(id: i32, direction: i32) -> i32 {
    unsafe { vox(21, id, direction, 0, 0, 0) }
}
pub fn turn(id: i32, quarters: i32, axis: i32) -> i32 {
    unsafe { vox(22, id, axis, quarters, 0, 0) }
}
pub fn flip(id: i32, axis: i32) -> i32 {
    unsafe { vox(23, id, axis, 0, 0, 0) }
}
pub fn pos(id: i32, axis: i32) -> i32 {
    unsafe { vox(4, id, axis, 0, 0, 0) }
}
pub fn velocity(id: i32, x: i32, y: i32, z: i32) -> i32 {
    unsafe { vox(5, id, x, y, z, 0) }
}
pub fn kick(id: i32, x: i32, y: i32, z: i32) -> i32 {
    unsafe { vox(5, id, x, y, z, 1) }
}
pub fn spawn(model: i32, x: i32, y: i32, z: i32, dynamic: i32) -> i32 {
    unsafe { vox(6, model, x, y, z, dynamic) }
}
pub fn despawn(id: i32) -> i32 {
    unsafe { vox(7, id, 0, 0, 0, 0) }
}
pub fn strike(id: i32, x: i32, y: i32, z: i32, radius: i32) -> i32 {
    unsafe { vox(8, id, x, y, z, radius) }
}
pub fn camera(x: i32, y: i32, z: i32) {
    unsafe {
        vox(9, x, y, z, 0, 0);
    }
}
pub fn contact(id: i32, other: i32) -> i32 {
    unsafe { vox(10, id, other, 0, 0, 0) }
}
pub fn random_int() -> i32 {
    unsafe { vox(11, 0, 0, 0, 0, 0) }
}
pub fn speed(id: i32, axis: i32) -> i32 {
    unsafe { vox(12, id, axis, 0, 0, 0) }
}
pub fn next_id(after: i32) -> i32 {
    unsafe { vox(13, after, 0, 0, 0, 0) }
}
pub fn teleport(id: i32, x: i32, y: i32, z: i32) -> i32 {
    unsafe { vox(14, id, x, y, z, 0) }
}
pub fn set_asset(id: i32, model: i32) -> i32 {
    unsafe { vox(15, id, model, 0, 0, 0) }
}
pub fn label(mut x: i32, y: i32, text: &str, rgb: i32) {
    for bytes in text.as_bytes().chunks(4) {
        let mut word = [0; 4];
        word[..bytes.len()].copy_from_slice(bytes);
        unsafe {
            vox(19, x, y, i32::from_le_bytes(word), rgb, 0);
        }
        x = x.saturating_add(36);
    }
}
#[repr(i32)]
pub enum Priority {
    Input = 1,
    Normal = 2,
    Background = 3,
}
#[repr(i32)]
pub enum Write {
    Motion = 5,
    Spawn = 6,
    Despawn = 7,
    Strike = 8,
    Camera = 9,
    Teleport = 14,
    SetAsset = 15,
    Follow = 17,
    Face = 21,
    Turn = 22,
    Flip = 23,
    Voxel = 24,
    Shoot = 25,
    WorldChar = 28,
}
/// Queue a write without waiting for its result. Arguments follow the synchronous ABI.
pub fn queue(priority: Priority, op: Write, [a, b, c, d, e]: [i32; 5]) -> bool {
    unsafe { vox(((priority as i32) << 8) | op as i32, a, b, c, d, e) != 0 }
}
/// Follow the body at a local offset and look ahead along horizontal motion.
pub fn follow(id: i32, x: i32, y: i32, z: i32, lead_ms: i32) -> i32 {
    unsafe { vox(17, id, x, y, z, lead_ms) }
}
/// Return the nearest breakable body in range of the given origin, or zero.
pub fn nearest_breakable(id: i32, radius: i32) -> i32 {
    unsafe { vox(18, id, radius, 0, 0, 0) }
}

pub fn voxel(x: i32, y: i32, z: i32, rgb: i32) {
    unsafe {
        vox(24, x, y, z, rgb, 0);
    }
}
pub fn shoot(id: i32, vx: i32, vy: i32, vz: i32, rgb: i32) -> i32 {
    unsafe { vox(25, id, vx, vy, vz, rgb) }
}
pub fn hit(shot: i32) -> i32 {
    unsafe { vox(26, shot, 0, 0, 0, 0) }
}
pub fn hit_at(shot: i32, axis: i32) -> i32 {
    unsafe { vox(27, shot, axis, 0, 0, 0) }
}
pub fn world_text(text: &str, mut x: i32, y: i32, z: i32, rgb: i32) {
    for c in text.bytes() {
        unsafe {
            vox(28, x, y, z, c.into(), rgb);
        }
        x = x.saturating_add(6);
    }
}
pub fn trajectory(shot: i32, gravity: i32, life: i32) -> bool {
    unsafe { vox(29, shot, gravity, life, 0, 0) != 0 }
}
pub fn play_clip(id: i32, clip: i32) -> bool {
    unsafe { vox(30, id, clip, 0, 0, 0) != 0 }
}
pub fn tone(hz: i32, ticks: i32, channel: i32, mode: i32, level: i32) -> bool {
    unsafe { vox(31, channel, hz, ticks, mode, level) != 0 }
}
pub fn debris_lifetime(ticks: i32) {
    unsafe {
        vox(32, ticks, 0, 0, 0, 0);
    }
}

pub fn voice(chip: i32, lane: i32) -> i32 {
    if (0..4).contains(&chip) && (0..4).contains(&lane) {
        chip * 4 + lane
    } else {
        -1
    }
}
pub fn wave_sample(chip: i32, index: i32, value: i32) -> bool {
    unsafe { vox(33, chip, index, value, 0, 0) != 0 }
}
pub fn sound(channel: i32, pan: i32, envelope: i32, sweep: i32, period: i32) -> bool {
    unsafe { vox(34, channel, pan, envelope, sweep, period) != 0 }
}
pub fn music(track: i32, repeat: bool) -> bool {
    unsafe { vox(35, track, repeat as i32, 0, 0, 0) != 0 }
}
pub fn sfx(instrument: i32, note: i32, channel: i32, ticks: i32, level: i32) -> bool {
    unsafe { vox(36, instrument, note, channel, ticks, level) != 0 }
}

pub fn named(name: &str) -> i32 {
    let key = name
        .encode_utf16()
        .fold(0i32, |h, c| h.wrapping_mul(31).wrapping_add(c as i32));
    unsafe { vox(37, key, 0, 0, 0, 0) }
}
pub fn log_value(tag: i32, value: i32) {
    unsafe {
        vox(38, tag, value, 0, 0, 0);
    }
}
pub fn watch(slot: i32, value: i32) {
    unsafe {
        vox(39, slot, value, 0, 0, 0);
    }
}
