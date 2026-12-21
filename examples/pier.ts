import { player, pressed, held, text, A, B, L1, R1, START } from "./vox";

// Button changes arrive before physics.
export function input(): void {
  if (pressed(R1)) player.jump();
  if (pressed(A)) player.smash();
  if (pressed(B)) player.drop(1);
  if (pressed(START)) reset();
}

// One update per simulation tick.
export function update(): void {
  if (player.y < -60) reset();
  player.move(held(L1) ? 40 : 24);
  player.follow();
  text("PIER    K SMASH    L DROP    SPACE JUMP");
}

function reset(): void {
  player.teleport(-4, 4, 4);
  player.velocity(0, 0, 0);
}
