// Load this script with the Snake scene. Fire at the cherry with K.
import { player, body, tone, voice, pressed, A, ticks, hit, hitAt, text, voxel, worldText, view } from "./vox";

let shot = 0, fired = 0, flash = 0, x = 0, y = 0, z = 0;

export function init(): void {
  view(18, 32, 390);
}
export function input(): void {
  if (pressed(A) && !shot) {
    fired = ticks();
    shot = player.shoot(72, 0, 0, 0xffed99);
  }
}
export function update(): void {
  text("K  FIRE", 28, 12);
  const target = hit(shot);
  if (target) {
    const other = body(target);
    x = other.x + hitAt(shot, 0);
    y = other.y + hitAt(shot, 1);
    z = other.z + hitAt(shot, 2);
    tone(1600, 8, voice(3, 3), 1, 8);
    flash = 30;
    shot = 0;
  }
  if (shot && ticks() - fired >= 180) shot = 0;
  if (flash > 0) {
    const r = (30 - flash) / 2;
    worldText("HIT", x - 7, y + 10 + r, z, 0x99ffcc);
    for (let i = 0; i < 8; ++i) {
      voxel(x + (i & 1 ? r : -r), y + (i & 2 ? r : -r), z + (i & 4 ? r : -r), 0xffbb33);
    }
    --flash;
  }
}
