# Voxamatic

A Rust voxel studio and game runtime. [Open Studio on GitHub Pages](https://isaiahpettingill.github.io/Voxamatic/) or [download a desktop release](https://github.com/isaiahpettingill/Voxamatic/releases/latest).

## Play Snake

Press **F8**, then **D** to take the first cherry. Use **WASD** or the **arrow keys** to steer. The board starts aligned with the screen. Steering follows the screen when you rotate the board. Each bite grows your snake. Keep clear of the rim and your tail. Fill all 160 squares to win.

- Tap **Left Shift** (L1) to rotate the board 90° counterclockwise or **Space** (R1) to rotate clockwise. You can rotate while paused.
- Press **Right Alt** (Select) to toggle the isometric view.
- Hold **K** (A button) to sprint. A bite at sprint speed scores double.
- Eat again within three seconds to build a multiplier up to 5×. Every third fruit starts gold for four seconds and is worth five times as much.
- Press **Enter** to pause or resume. After a crash, press **K** or **Enter** and choose a direction to retry. The best score lasts until you leave Play with **Esc**.

The [starter script](examples/snake.ts) uses the first four placements for the snake and the fifth for the fruit. Edit their models in **Voxels**. Change STEP, BOOST, and GOLD_TIME in **Code** to tune the game. The C and Rust templates still use the Pier physics scene.

| Controller | Keyboard | Mask |
|---|---|---|
| Up, Left, Down, Right | W, A, S, D or arrow keys | 1, 2, 4, 8 |
| X, Y, A, B | I, J, K, L | 16, 32, 64, 128 |
| L1, R1 | Left Shift, Space | 256, 512 |
| Start, Select | Enter, Right Alt | 1024, 2048 |

The engine reads physical keys. The browser or OS can intercept reserved shortcuts.

## Studio on a phone or tablet

Open Studio in a browser. Tap **Play**, then tap the right arrow to start Snake. Hold **A** with your other thumb to sprint. Slide between arrows to turn. Tap **L1** or **R1** to rotate the board. Tap **Select** for the isometric view. Tap **Start** to pause or resume and **Stop** to return to the editor. Rotate the phone to put the controls beside the game.

- **World** — Tap **Assets** and choose a model. Tap the grid to place it. Use **Grid** to set the height, change the snap distance, or stack on a surface. To change an existing object, tap **Select**, tap the object, then open **Details** to turn, flip, or edit it.
- **Camera** — Choose **Orbit** and drag to rotate. In World, use **Pan** to move the view. Pinch to zoom or use the zoom buttons. **Fit** restores the original view.
- **Voxels** — Open the menu at the top left. Select **Voxels**, then tap the brush name to choose a tool. Paint on the model or choose **Slice** and select an axis and layer. To extend a face, choose **3D**, select **Extrude**, and drag the face.
- **Code**, **Music**, and **Project** are in the same menu. Open **Project** to import a cartridge or script. **Save** downloads an editable project.

## Save, recover and share

**Save** in the browser downloads a `.vxproject`. Open this file in the browser or run `voxamatic MyGame.vxproject` on desktop. The ZIP contains the format identifier, scene, music, palette, objects and AssemblyScript source. Saving works with compile errors. When you edit a cartridge with no source, Studio preserves its compiled module and cover. Importing a script replaces that module on the next successful build.

Use **Project → Export .vxgame** to publish a game. Keep the editable project. **Download .ts** exports only the entry script. Native directory projects keep their existing manifest and model directory.

Open **Project → Projects and recovery** to start a blank model, Snake, Pier or Visual rules. Browser edits create local revisions in IndexedDB after you lift your finger. The browser keeps eight revisions per project. Open a revision as a copy to keep the original history. Private browsing, storage limits or clearing site data can remove backups. Save a file before leaving the page. The browser can cache Studio and the compiler after the first online visit. Use HTTPS or localhost.

### Draw and place

- On a phone, tap the brush name, then **Shapes and selection**. On desktop use **More**. For Line, Rectangle, Box, Sphere or Select, tap two points. Change layers between taps for a volume. Sphere uses a center and a point on its radius. Fill stays on one slice. Replace affects the matching color throughout the model.
- For Lasso, trace a region and choose **Options → Close lasso**. Copy or cut the selection, then tap the destination of its minimum corner. The signed axis buttons move selected paint one voxel. Use the mirror toggles, brush radius and offset cursor for detail work. Pin colors with **+ Color**. Resize crops paint outside the new cube. Undo restores it.
- Pinch and drag with two fingers to zoom and pan a slice. Use two fingers in 3D to orbit a model or pan the world. Rotate the phone for a split view. Onion skin shows adjacent slices and highlights neighboring animation frames.
- Drop a PNG or VOX file on the native window, or use **Open** in the browser. Import adds one asset. PNG images up to 64 × 64 become a flat layer. Transparent pixels stay empty. VOX supports one model up to 64³ with an explicit RGBA palette. Export one slice as PNG or the composed model as VOX with up to 255 colors in **Details → Import and export**.
- Drag a thumbnail into World or select an asset and tap the grid. Use the **Drag** handle on touch screens. **Grid** on phones and **Tools** on desktop include repeat counts along X and Z, continuous placement, fine movement, duplicate on drag, multi-select and a camera frame. The frame estimates the initial camera before script overrides.
- In Details, assign an object name or group. Search by name, group, asset or ID. Select a group to move or duplicate its members, or turn and flip each around its own center. Lock and visibility apply to the editor. Hidden objects still run in Play.

### Code and testing

**Visual rules** starts with a working movement example. Choose a trigger, a body and an action. **Show source** displays the generated AssemblyScript. Editing it switches to text mode. Studio only regenerates code if the complete file still matches the rule description.

**Insert** lists scene bodies and asset indices. **Complete** offers SDK functions or member names based on the prefix at the cursor. **Go to** lists functions. Import any SDK names you use from `./vox`. **Rule** inserts a conditional statement at the cursor.

In Play, open **Debug** for frame interval, ticks, body and effect counts, queue depths, 16 integer watch slots and the latest 32 tagged values. Use `watch(0, player.x)` and `logValue(1, ticks())` in AssemblyScript. C and Rust use `log_value`. The browser accepts standard mapped gamepads, including the left stick. The project dashboard can swap the touch controls, change their shape or hide them.

In compact **Music**, select the chip, channel and row. Tap a key to write a note and advance. **Keys** hides the keyboard. **Roll** switches to a one-octave pitch grid. Tap a pitch to set or clear it. Each row holds one note per channel. Use **Instrument** to edit the patch and **Song** to arrange patterns.

## Turn or flip a model

In World, choose a model to stamp or select an existing object. Use **Turn** on X, Y or Z for a quarter turn. Hold Shift to reverse it. **Flip** mirrors the chosen axis. **Reset** restores the original orientation. Linked parts have the same controls. Each instance pivots around the center of its model cube and keeps its position. Changes to the source model update all instances.

```ts
player.face(1);    // Absolute direction, 0 east, 1 south, 2 west, 3 north
player.turn(-1);   // Relative quarter turn about Y
player.turn(1, 2); // Quarter turn about Z
player.flip(0);    // Mirror X
```

Axes are X = 0, Y = 1 and Z = 2. Face resets any prior flips or turns. C and Rust use the same calls with a body ID first and explicit arguments. Snake uses one head for every direction. With its isometric camera, D moves down-right, W up-right, A up-left and S down-left. Game labels use a 5 × 7 voxel font, with the existing 9-unit advance.

## Create a project

Run the installed executable as `voxamatic`, or use `cargo run --release --` in its place. With no arguments, Studio opens the current project or creates an AssemblyScript starter under the home directory in `Voxamatic/Snake`.

```sh
voxamatic new Snake
voxamatic Snake
voxamatic build Snake
voxamatic pack Snake
voxamatic Snake/game.vxgame
```

### Start with AssemblyScript

Open **Code**, edit `main.ts`, then press F8 to compile and play. Escape returns to the editor. **Build** checks your code without starting the game. Click an API example to copy it. The [editor widget](https://github.com/p4ymak/egui_code_editor) runs on desktop and web.

```ts
import { player, pressed, R1, text } from "./vox";

export function input(): void {
  if (pressed(R1)) player.jump();
}

export function update(): void {
  player.move();
  player.follow();
  text("WASD to move, Space to jump");
}
```

The original object with ID 1 is `player`. Give it a dynamic body for this example. Use `body(2)` for ID 2 or `named("gate")` for a named object. ID 0 means no match. Use unique names and ASCII for compatibility with the C helper. Legacy scenes receive IDs in placement order on load. Removing an object leaves a gap. Asset indices start at zero. See [vox.ts](sdk/vox.ts) for all the functions and [Pier](examples/pier.ts) for the physics example. Studio compiles the entry file and its `./vox` import locally. Desktop packages include the compiler. **External editor** opens the source in the system application. Set `VOXAMATIC_EDITOR` to override it.

To resume an editable project, open the `.vxproject` file. For older projects, open the cartridge, stop playback, then open the matching `.ts` file. The compiler runs in a browser worker. Source stays on the device.

### C and Rust

For C, use `voxamatic new SnakeC c`. Both C and Rust projects use external builds. Save the code, run Make in the project, then press Play to reload the WASM module. The C template includes an initial build. The reference command uses Clang and wasm-ld. From the project directory run

```sh
clang --target=wasm32 -ffreestanding -nostdlib -Os -Isdk -Wl,--no-entry,--export=update,--export-if-defined=init,--export-if-defined=input,--allow-undefined -o game.wasm main.c
```

For Rust, run `voxamatic new SnakeRust rust`, install the target with `rustup target add wasm32-unknown-unknown`, then use `make -C SnakeRust`. Without Make, run `cargo build --release --target wasm32-unknown-unknown` in the Rust project and copy `target/wasm32-unknown-unknown/release/game.wasm` to the project root. The Rust example binds K to jump.

### Manifest

Only the models directory and the path to the build product are required in `manifest.json`. Paths are relative to the project. Studio writes editable models and placements to `models/scene.json`. A missing scene starts with one empty sprite. Optional fields select the source file and describe the game.

```json
{
  "models": "models",
  "wasm": "game.wasm",
  "source": "main.ts",
  "title": "Snake",
  "author": "Your name",
  "license": "MIT"
}
```

Open **Project** to change title, author, and license. **Save** writes the project. **Pack .vxgame** creates a ZIP archive named `game.vxgame` using the current scene. Add a custom `cover.png` at the project root or use the automatic view of the saved camera position.

Format 1 uses four root files. The manifest stores the metadata, numeric format version, and entry, cover and scene filenames. The loader accepts up to 32 MiB of archive data and reads members in memory.

| Member | Limit |
|---|---|
| manifest.json | 16 KiB |
| game.wasm | 4 MiB |
| cover.png | 4 MiB, up to 2048 × 2048 |
| scene.json | 24 MiB |

## Author a world

1. Select **+ New**. Choose Sprite or Tile and 8³, 16³, 32³ or 64³. Click **Create**. Double-click a thumbnail to edit an existing asset.
2. Click a layer thumbnail or use the slider. Paint on any X, Y or Z slice with the left mouse button. Erase with the right button. Orbit the 3D preview to check the result.
3. Link earlier assets at integer offsets. Parts must fit inside the parent. Local paint covers the linked geometry. Erase it to reveal the source. Changes to a source propagate to every placement.
4. Open **World** and click an asset. Set **Y** and **Snap**, then click to place the preview. Hold Shift while stamping to use the height of the visible surface. Drag with the middle button to pan or the right button to orbit. Scroll to zoom. In **Select**, click an object and drag its X, Y or Z handle. Hold Shift for one-voxel steps. Click an instance in the grouped scene list to focus it. **Project** contains cartridge metadata and **Clear placements**. Undo restores the previous scene.
5. Each placement can be fixed or dynamic. Solid holds the model together. Chunk detaches 4³ regions, Slice detaches horizontal layers and Voxel detaches individual cells. A script calls strike to apply damage. Detached groups become solid bodies. A strike returns the number of groups detached. Small breaks can finish immediately. Larger breaks share a queue. After motion and projectile hits, each tick releases a batch of up to 32 bodies in rotation across strikes. It yields earlier if the frame deadline expires. Only released fragments have collision shapes and visible geometry. Debris expires after 600 ticks by default. Set `debrisLifetime(0)` to keep all debris, or supply a lifetime in ticks. This setting affects existing debris too. Ordinary objects never expire.

Use `view(45, 35, 370)` to set yaw and pitch in degrees and zoom in percent. The world has no wall at the display edge. During play the engine moves the physics origin when the camera moves 128 voxels from it on any axis. Bodies more than 4096 voxels from that origin on any axis pause until the camera returns. The scene stays in memory. World editing still uses floating-point view coordinates. Y is up. Dynamic bodies translate with locked rotation and continuous collision detection. The display clips to 192 × 112 × 192 voxels centered on the camera. Wgpu draws merged boxes with depth testing, directional light, edge highlights, distance haze and a contact shadow grid for visible dynamic bodies. Each 2×2 column stores its lowest caster. Browsers can use WebGPU or WebGL2. The 640 × 416 coordinate system sets the projection and HUD layout. The GPU rasterizes at the viewport resolution.

### Grid movement and effects

Game objects, fragments and shots occupy integer voxel coordinates. The camera can pan smoothly between them. Rapier uses floats within a 60 Hz simulation step. At the end of each step the engine moves the collider to a whole voxel and carries any unused displacement into the next tick. The renderer samples whole voxels along the path. Teleports discard old motion. Snake advances one tile over several ticks so the head moves through the intervening voxels.

The display batches temporary effects with the world. They have depth, can disappear behind a wall, and consume no physics bodies. Call these functions in `update()` for as many ticks as needed.

```ts
voxel(4, 12, 6, 0xffcc66);
worldText("HIT", 0, 14, 6, 0x99ffcc);
text("SCORE", 12, 12, 0xffffff);
```

`worldText` places 5×7 letters on the XY plane at the supplied lower-left corner. `text` draws the same voxel font in a camera-facing layer. Studio controls use desktop UI text.

To try projectiles, start with a fresh Snake scene, open [target.ts](examples/target.ts) in Code and press **F8**, then **K**. The shot starts at the center of the source model cube. Use `trajectory(shot, 80, 120)` to apply downward acceleration of 80 voxels/s² and set two seconds of remaining life. A shot ignores its owner, travels in a straight line, and stops at the first occupied voxel. By default it expires after three seconds. The velocity components are in voxels per second, clamped to ±512. A hit reports the target for one simulation tick. Scripts decide how to damage the object.

```ts
// Save the shot ID when firing.
shot = player.shoot(72, 0, 0, 0xffed99);

// Poll in update().
const target = hit(shot);
if (target) {
  body(target).strike(hitAt(shot, 0), hitAt(shot, 1), hitAt(shot, 2), 2);
}
```

In C and Rust, use `shoot(id, vx, vy, vz, rgb)`, `hit(shot)`, `hit_at(shot, axis)`, `voxel(x, y, z, rgb)` and `world_text(message, x, y, z, rgb)`. Hit coordinates are local to the target in its current orientation. A missing hit returns 0 for the target and −1 for its coordinates.

### Sculpt a model

Press X, Y or Z for side, top or front slices. Toggle **Plane** to hide the slice in the 3D editor. **3D only** gives the model the entire workspace. Right-drag to orbit, including below the model, and scroll to zoom.

| Tool | Operation |
| --- | --- |
| Paint | Recolor a voxel or draw on the current slice in empty space. |
| Add | Click a face to add its neighboring voxel. A red highlight indicates the model boundary. |
| Erase | Remove local paint. Right-click also erases. |
| Pick | Sample the visible color and return to Paint. |
| Depth | Set the thickness of a pixel along the selected axis. Numbers show the contiguous run of its color. Choose negative, centered or positive alignment. Reducing thickness can trim local paint in that run. |
| Extrude | On a slice, click a connected drawing to extend it by the specified number of layers. In 3D, click or drag an exposed face outward. Shift limits extrusion to one column. |

Extrusion preserves source colors, stops at occupied cells and clips to the model. Undo reverses a whole drag. Depth includes the original cell. Extend counts added cells.

## Animate a sprite

In **Voxels**, select **+ Frame** in the Animation panel. Pick a model of the same size and set its duration in ticks (60 per second). Add more frames, move them up with ↑, and use **Preview**. The sequence loops. Save the project to keep the sequence with the model.

Call `player.play(2)` once to start asset 2’s sequence. Call `player.play()` to freeze the current frame. The engine updates both geometry and collision shapes. It keeps the placement’s join and orientation. Damage stops the sequence so later frames cannot restore broken voxels. In C and Rust use `play_clip(id, 2)` or `play_clip(id, -1)`.

## Music tracker

Open **Music** in Studio. Snake includes an editable song. Press Space to listen. F8 runs the game. Save stores the score and instruments in the scene, including the copy in the cartridge. Older scenes open with an empty pattern.

1. Choose a chip and click a cell. The four columns are the two pulse voices, wave and noise. All four chips play together. M mutes a voice and S solos it.
2. Enter notes from C to B with `Z S X D C V G B H N J M`. Use minus and equals to change octaves. Click the piano to audition and double-click to enter a note. Arrow keys move the cursor. Delete clears a cell. Use Ctrl+C/X/V for a single note.
3. Each cell displays pitch, instrument index, level and duration in 60 Hz ticks. Select a note, adjust the controls and click **Write**. A blank cell lets the previous note finish. A note with level zero cuts it off.
4. In **Instrument**, use **+** to duplicate a patch before you change it. Select the wave channel and draw its 32 samples. Pulse and noise controls depend on the selected channel. Edits to an instrument apply to all notes that reference it.
5. Each beat has four rows. **Repeat** links the same pattern again. **Clone** makes an independent copy. **+ New** inserts a blank pattern. Use **Up** and **Down** to arrange the song order. Enable **Loop pattern** to hear one section.
6. Trigger the song once with `music(0)`. Use `music(0, false)` for one pass or `music(-1)` to stop. Play a patch directly with `sfx(0, 60, voice(0, 0), 10, 12)` for instrument 0, middle C, chip 0 pulse A, 10 ticks, level 12. C and Rust require all arguments. Keep a voice free for game sounds.

The sequencer counts output samples with a fractional remainder. Changes take effect on subsequent notes. Each channel plays one note at a time.

## Sound and music

The software mixer models four independent Game Boy-style chips. Each chip has four voices and its own 32-sample wave table. The interface uses Hz and game ticks. It does not emulate hardware registers or cycle timing.

| Lane | Voice | Mode |
|---|---|---|
| 0 | Pulse with pitch sweep | Duty 0–3 selects 12.5%, 25%, 50%, 75% |
| 1 | Pulse | Same duty settings |
| 2 | Wave | Set samples 0–31 with `waveSample(chip, index, value)` using values 0–15 |
| 3 | Noise | 0 selects a 15-bit sequence, 1 selects a 7-bit sequence |

```ts
import { voice, sound, tone, pressed, A } from "./vox";

export function update(): void {
  if (pressed(A)) {
    const lead = voice(0, 0);
    sound(lead, 0, -2, 3, 4);
    tone(440, 12, lead, 2, 12);
    tone(110, 12, voice(1, 2), 0, 8);
  }
}
```

- `voice(chip, lane)` selects one of 16 channels. Both indices start at 0.
- `tone(hz, ticks, channel, mode, level)` triggers a note at level 0–15. Zero Hz stops it. A new trigger replaces the previous note on that channel. AssemblyScript defaults to `tone(hz, 6, 0, 2, 10)`.
- `sound(channel, pan, envelope, sweep, period)` configures future notes. Pan is −1 for left, 0 for both, 1 for right. Envelope steps the level up or down every 1–7 units of 1/64 second on pulse and noise. Negative values fade out. Sweep adds or subtracts a fraction of the pitch every 1–7 units of 1/128 second on lane 0. A sweep of −3 subtracts 1/8. Zero disables the effect.
- C and Rust use the same argument order and spell `wave_sample` and `debris_lifetime` with underscores. See [Snake](examples/snake.ts) for a loop that keeps music and effects on separate chips.

## Write a cartridge

See [the C header](sdk/vox.h), [Rust SDK](sdk/rust/src/lib.rs), [C demo](examples/pier.c), and [Rust demo](sdk/rust/examples/hop.rs). Export a zero-argument update function with no return value. Optional init runs once. The only host import is env.vox, with six i32 arguments (opcode and five operands) and one i32 result. No WASI imports are available. Each simulation tick calls update before advancing physics by 1/60 second. Desktop Studio runs simulation on a worker. Key transitions wake it immediately. It combines pending presses, keeps the latest held state and publishes snapshots for rendering. The web build runs cooperatively on the browser thread. Both use a soft 6 ms simulation slice. The scheduler uses the previous solve time to defer physics to a fresh slice when needed. During catch-up, background writes share a quarter of the remaining slice after a solve. At a host boundary, unfinished WASM resumes with the previous call’s result next frame. A single host operation or Rapier step can run past the deadline. There are no per-operation charges. The 16 MiB guest memory sandbox and a separate one-million-unit WASM watchdog per callback protect the player from runaway scripts.

Export an optional zero-argument `input` function to react to button changes before queued physics, even between simulation ticks. A suspended callback finishes first. The next `update` still receives the accumulated press edges. Handle each action in one callback to avoid applying it twice.

Ordinary calls return their result immediately. For independent writes, use `vx_queue(VX_INPUT, VX_SPAWN, model, x, y, z, 1)` in C or `queue(Priority::Input, Write::Spawn, [model, x, y, z, 1])` in Rust. The return value indicates acceptance only. Each priority runs in submission order. Input batches run first, normal batches before physics, and background batches after pending physics. SDK labels pack four characters per host call. Existing single-character calls remain supported.

- held and pressed return button masks. ticks measures simulation time. random_int uses a reproducible seed.
- Placement IDs start at 1 in scene order. Deleting a placement changes subsequent initial IDs on the next play. Asset indices start at 0. next_id iterates live handles, ending at 0. A failed spawn returns 0.
- pos and speed use axes 0, 1 and 2. Positions are integers. The SDK rounds speed to whole units. velocity sets voxels per second. kick adds velocity. teleport moves a body. set_asset changes its model, collision shape and join.
- contact reads the previous physics step. Use 0 for any other body. nearest_breakable finds a non-solid target within range. strike takes local voxel coordinates and a radius. despawn removes a body.
- camera sets a world-space target. follow tracks a body at a local offset with 0–500 ms of horizontal look-ahead. label draws ASCII text with a 24-bit RGB color each frame.

## Physics performance

Rapier uses stable SIMD on desktop and in the packaged web engine. The web engine requires WebAssembly SIMD support. Guest cartridges still target plain WebAssembly. Enhanced determinism stays off, so exact cross-platform physics replays are not guaranteed.

Fixed-only scenes skip the rigid-body solver unless removals need processing. Animations, voxel shots and fragment queues still advance. A single merged box uses a direct cuboid at its local offset. Irregular models keep their compound collision shapes. The solver runs at 60 Hz with four solver iterations and up to four continuous collision detection substeps.

Run `cargo bench --bench physics` for mean, median and 95th-percentile times. It measures simulation ticks for Snake, Pier, 256 stacked bodies and a 512-fragment break. It excludes scene creation, the initial strike, scripts and rendering.

## Build and release

Use stable Rust with Cargo and a graphics driver. Linux builds also need pkg-config and the ALSA development package (`libasound2-dev` on Ubuntu, `alsa-lib` on Arch). For local AssemblyScript builds, install Node 22 and run `npm ci --ignore-scripts` once at the repository root. Run `cargo test --workspace --release --locked` and `cargo run --release`. For the browser install the wasm32 target and `cargo install wasm-bindgen-cli --version 0.2.130 --locked`, then run `bash packaging/web.sh`. Serve `target/site` over HTTPS or localhost.

Linux builds include an AppImage desktop entry, icon, AppStream metadata and a cartridge MIME definition. The desktop integration tool determines whether it registers custom MIME types. The Windows NSIS installer registers the file type per user. Projects remain in the user's files after uninstall.

Each push to main publishes a version based on the workflow run number after all three build jobs pass. A rerun preserves the original release. CI publishes package checksums and GitHub build provenance. The updater in CI-built desktop packages checks GitHub Releases at startup. Use **Help → Check for updates** for a manual check. It verifies the size and SHA-256 reported by GitHub and requires confirmation before restart. It does not verify an independent publisher signature. Linux self-replacement requires a writable AppImage. Other Linux installations use the release link. Windows starts the per-user installer. Web deployments update through Pages.

## License

The engine, SDKs and examples use [0BSD](LICENSE). Choose a separate license for each game. The license field starts empty.
