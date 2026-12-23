// Snake • edit these values to change the pace.
import { Body, body, spawn, view, voice, music, tone, text, voxel, random, held, pressed,
         UP, LEFT, DOWN, RIGHT, L1, R1, SELECT, START, A } from "./vox";

const STEP = 14, BOOST = 6, GOLD_TIME = 240;
const WIDTH = 16, CELLS = WIDTH * 10;
const READY = 0, RUN = 1, PAUSE = 2, CRASH = 3, WIN = 4;
const EAST = 0, SOUTH = 1, WEST = 2, NORTH = 3;
const GREEN = 0xb9ee69, WHITE = 0xfff3de, RED = 0xff7085, GOLD = 0xffce61;

const snake = [body(1), body(2), body(3), body(4)];
const fruit = body(5);
const cells = new StaticArray<i32>(CELLS);
let state = READY, dir = EAST, turn = -1, second = -1;
let food = 89, clock = 0, phase = 0, gold = 0;
let score = 0, best = 0, combo = 0, chain = 0;
let burst = 0, origin = 0, gain = 0;

function x(cell: i32): i32 { return (cell % WIDTH - 8) * 8; }
function z(cell: i32): i32 { return (cell / WIDTH - 5) * 8; }

let rotation = 0;
let isometric = false;
function setCamera(): void {
  // The long edge needs more vertical space after a quarter turn.
  const yaw = 90 * rotation;
  if (isometric) view(yaw + 45, 35, 370);
  else view(yaw, 60, (rotation & 1) ? 275 : 440);
}

export function init(): void {
  setCamera();
  reset();
}

function reset(): void {
  while (snake.length > 4) snake.pop().remove();
  state = READY;
  dir = EAST;
  turn = second = -1;
  score = clock = phase = gold = combo = chain = burst = 0;
  for (let i = 0; i < 4; ++i) {
    cells[i] = 85 - i;
    snake[i].teleport(x(cells[i]), 0, z(cells[i]));
  }
  snake[0].face(EAST);
  food = 89;
  fruit.asset = 2;
  fruit.teleport(x(food), 0, z(food));
}

// Keep two corners in order, even when both keys arrive within one step.
function steer(d: i32): void {
  if (state == READY) {
    state = RUN; music(0);
    if (d == WEST) {
      for (let i = 0; i < 4; ++i) cells[i] = 85 + i;
    }
    dir = d;
    clock = 0;
  } else if (state == RUN) {
    const last = turn < 0 ? dir : turn;
    if ((last & 1) == (d & 1)) return;
    if (turn < 0) turn = d;
    else if (second < 0) second = d;
  }
}

export function input(): void {
  // Rotate the board, leaving the snake and queued turns in world coordinates.
  if (pressed(L1 | R1 | SELECT)) {
    if (pressed(L1)) rotation = (rotation + 3) & 3;
    if (pressed(R1)) rotation = (rotation + 1) & 3;
    if (pressed(SELECT)) isometric = !isometric;
    setCamera();
  }
  if (state >= CRASH) {
    if (pressed(START | A)) reset();
    return;
  }
  if (pressed(START)) {
    if (state == RUN) { state = PAUSE; music(-1); }
    else if (state == PAUSE) { state = RUN; music(0); }
    return;
  }
  if (pressed(UP)) steer((NORTH - rotation) & 3);
  if (pressed(LEFT)) steer((WEST - rotation) & 3);
  if (pressed(DOWN)) steer((SOUTH - rotation) & 3);
  if (pressed(RIGHT)) steer((EAST - rotation) & 3);
}

// Pick an empty cell in one pass, even when only one space is left.
const occupied = new StaticArray<bool>(CELLS);
function scatter(): void {
  for (let i = 0; i < CELLS; ++i) occupied[i] = false;
  for (let i = 0; i < snake.length; ++i) occupied[cells[i]] = true;
  let skip = random(CELLS - snake.length);
  for (let i = 0; i < CELLS; ++i) {
    if (!occupied[i] && skip-- == 0) {
      food = i;
      break;
    }
  }
  gold = (snake.length - 3) % 3 == 0 ? GOLD_TIME : 0;
  fruit.asset = gold ? 3 : 2;
  fruit.teleport(x(food), 0, z(food));
}

function eat(): void {
  combo = chain > 0 ? min(5, combo + 1) : 1;
  chain = 180;
  gain = (gold ? 50 : 10) * combo * (held(A) ? 2 : 1);
  tone(gold ? 988 : 440 + combo * 55, 9);
  score += gain;
  best = max(best, score);
  origin = food;
  burst = 24;

  if (snake.length == CELLS) {
    state = WIN; music(-1); tone(1320, 30, 1);
    fruit.teleport(0, -100, 0);
  } else scatter();
}

// Move each segment along its grid edge, one or two whole voxels at a time.
let duration = STEP;
function advance(): void {
  if (clock == 0 && turn >= 0) {
    dir = turn;
    turn = second;
    second = -1;
  }
  const head = cells[0];
  const col = head % WIDTH;
  const next = head + (dir == EAST ? 1 : dir == WEST ? -1 : dir == NORTH ? -WIDTH : WIDTH);
  if (next < 0 || next >= CELLS || (col == 0 && dir == WEST) || (col == WIDTH - 1 && dir == EAST)) {
    state = CRASH; music(-1); tone(110, 22, voice(0, 1), 2);
    return;
  }

  // The old tail vacates its square on this step.
  for (let i = 1; i < snake.length - 1; ++i) {
    if (cells[i] == next) {
      state = CRASH; music(-1); tone(110, 22, voice(0, 1), 2);
      return;
    }
  }
  if (clock == 0) {
    duration = held(A) ? BOOST : max(8, STEP - (snake.length - 4) / 3);
    snake[0].face(dir);
  }
  const distance = (8 * ++clock + duration / 2) / duration;
  for (let i = 0; i < snake.length; ++i) {
    const from = cells[i];
    const to = i == 0 ? next : cells[i - 1];
    snake[i].teleport(x(from) + (x(to) - x(from)) * distance / 8, 0,
                      z(from) + (z(to) - z(from)) * distance / 8);
  }
  if (clock < duration) return;
  clock = 0;
  const tail = cells[snake.length - 1];
  if (next == food) snake.push(spawn(1, x(tail), 0, z(tail), false));
  for (let i = snake.length - 1; i > 0; --i) cells[i] = cells[i - 1];
  cells[0] = next;
  if (next == food) eat();
}

function animate(): void {
  if (++phase % 12 == 0) fruit.teleport(x(food), (phase / 12) % 2, z(food));
  if (burst) --burst;
}

// Sparks are transient voxels, independent of the physics scene.
function drawBurst(): void {
  if (!burst) return;
  const age = 24 - burst;
  for (let i = 0; i < 12; ++i) {
    const r = 2 + age * (3 + i % 3) / 6;
    const dx = i % 3 - 1;
    const dz = i / 3 % 3 - 1;
    const h = 7 + age * (24 + i % 4 * 3 - age) / 16;
    voxel(x(origin) + 4 + dx * r, h, z(origin) + 4 + dz * r, i % 2 ? GOLD : WHITE);
  }
}

// Draw digits without allocating strings during play.
const digits = ["0","1","2","3","4","5","6","7","8","9"];
function numberAt(n: i32, right: i32, y: i32, color: i32): void {
  if (n >= 10) numberAt(n / 10, right - 9, y, color);
  text(digits[n % 10], right, y, color);
}

export function update(): void {
  if (state == RUN) {
    if (gold && --gold == 0) fruit.asset = 2;
    if (chain) --chain;
    advance();
  }
  if (state <= RUN) animate();
  drawBurst();

  text("SNAKE", 30, 9, GREEN);
  text("SCORE", 221, 9, WHITE);
  numberAt(score, 321, 9, GOLD);
  text("BEST", 491, 9, WHITE);
  numberAt(best, 599, 9, GOLD);
  if (chain) {
    text("x", 344, 9, GREEN);
    numberAt(combo, 353, 9, GREEN);
  }
  if (burst && state == RUN) {
    text("+", 375, 9, GOLD);
    numberAt(gain, 402, 9, GOLD);
  }
  if (state == READY) text("MOVE TO START    L1 R1 ROTATE    A BOOST    SELECT VIEW", 72, 388, WHITE);
  else if (state == PAUSE) text("PAUSED    START TO RESUME    L1 R1 ROTATE    SELECT VIEW", 68, 388, GOLD);
  else if (state >= CRASH) {
    text(state == WIN ? "BOARD CLEAR!" : "CRASH!", 146, 388, state == WIN ? GREEN : RED);
    text("A OR START TO RETRY", 302, 388, WHITE);
  } else {
    text(held(A) ? "BOOST x2" : "A BOOST x2", 30, 388, held(A) ? GREEN : WHITE);
    if (gold) {
      text("GOLD x5   s", 188, 388, GOLD);
      numberAt((gold + 59) / 60, 269, 388, GOLD);
    }
    if (chain) {
      const tenths = (chain + 5) / 6;
      text("CHAIN  . s", 329, 388, GREEN);
      numberAt(tenths / 10, 383, 388, GREEN);
      numberAt(tenths % 10, 401, 388, GREEN);
    }
    text("START PAUSE", 498, 388, WHITE);
  }
}
