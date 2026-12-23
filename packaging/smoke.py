"""Run in CI with the locally built Pages directory served on loopback."""
from zipfile import ZipFile
from threading import Thread
from pathlib import Path
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from functools import partial
from playwright.sync_api import sync_playwright

server = ThreadingHTTPServer(("127.0.0.1", 0), partial(SimpleHTTPRequestHandler, directory="target/site"))
Thread(target=server.serve_forever, daemon=True).start()
with sync_playwright() as pw:
    browser = pw.chromium.launch(args=["--enable-unsafe-swiftshader"])
    page = browser.new_page(viewport={"width": 1280, "height": 800})
    # Headless Chromium mutes speakers. Check the actual Web Audio samples.
    page.add_init_script("""
        window.hasSound = false;
        const start = AudioBufferSourceNode.prototype.start;
        AudioBufferSourceNode.prototype.start = function(...args) {
            if (!window.hasSound && this.buffer) {
                window.hasSound = this.buffer.getChannelData(0).some(v => Math.abs(v) > 0.001);
            }
            return start.apply(this, args);
        };
    """)
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.on("console", lambda msg: print(msg.type, msg.text[:800]))
    def mobile():
        phone = browser.new_page(viewport={"width": 390, "height": 844},
                                 is_mobile=True, has_touch=True, device_scale_factor=2)
        phone.on("pageerror", lambda e: errors.append(str(e)))
        phone.goto(f"http://127.0.0.1:{server.server_port}")
        phone.wait_for_selector("canvas[data-ready]", timeout=45000)
        phone.wait_for_function("document.querySelector('canvas').width === 780")
        def tap(x, y):
            phone.touchscreen.tap(x, y)
            phone.wait_for_timeout(400)

        # Place on the grid. Undo must restore the original scene.
        tap(80, 114)
        tap(235, 500)
        phone.wait_for_selector('canvas[data-dirty="true"]',timeout=8000)
        tap(103, 24)
        phone.wait_for_selector('canvas[data-dirty="false"]',timeout=8000)
        tap(35, 25)  # World menu
        tap(28, 102)  # Voxels
        tap(194, 484)  # paint directly on the head
        phone.wait_for_selector('canvas[data-dirty="true"]',timeout=8000)
        tap(103, 24)
        phone.wait_for_selector('canvas[data-dirty="false"]',timeout=8000)
        tap(175, 70)  # Slice
        tap(66, 253)
        phone.wait_for_selector('canvas[data-dirty="true"]',timeout=8000)
        phone.screenshot(path="target/mobile-slice.png")
        tap(103, 24)
        phone.wait_for_selector('canvas[data-dirty="false"]',timeout=8000)
        tap(350, 24)
        phone.wait_for_selector('canvas[data-playing="true"]')
        phone.wait_for_selector('#pad button:visible')
        phone.wait_for_function("Number(document.querySelector('canvas').dataset.tick) > 3")
        session = phone.context.new_cdp_session(phone)
        def point(bit):
            box = phone.locator(f'button[data-bit="{bit}"]').bounding_box()
            return dict(x=box["x"]+box["width"]/2, y=box["y"]+box["height"]/2)
        right, up, boost = point(3), point(0), point(9)
        def touches(event, points):
            session.send("Input.dispatchTouchEvent", dict(type=event, touchPoints=points))
        touches("touchStart", [right, boost])
        phone.wait_for_selector('#pad button.active[data-bit="3"]',timeout=5000)
        assert phone.locator("#pad button.active").count() == 2
        touches("touchMove", [up, boost])
        phone.wait_for_selector('#pad button.active[data-bit="0"]',timeout=5000)
        touches("touchEnd", [])
        phone.wait_for_selector("#pad button.active", state="detached",timeout=5000)
        phone.set_viewport_size({"width": 844, "height": 390})
        phone.wait_for_function("document.querySelector('canvas').height === 780")
        phone.screenshot(path="target/mobile-play.png")
        canvas = phone.locator("canvas").bounding_box()
        assert point(3)["x"] < canvas["x"]
        assert point(5)["x"] > canvas["x"] + canvas["width"]
        tap(canvas["x"]+21, 25)
        phone.wait_for_selector('canvas[data-playing="false"]',timeout=8000)
        phone.wait_for_selector("#pad", state="hidden")
        phone.set_viewport_size({"width": 390, "height": 844})
        phone.wait_for_function("document.querySelector('#studio').width === 780")
        with phone.expect_download() as saved:
            tap(196, 24)
        assert saved.value.suggested_filename.endswith(".vxproject")
        with ZipFile(saved.value.path()) as project:
            assert project.read("main.ts").decode() == Path("examples/snake.ts").read_text()
            assert b'"last_id"' in project.read("scene.json")
        phone.wait_for_selector('#studio[data-backup]')
        phone.evaluate("vxDashboard()")
        phone.locator("summary").first.click()
        phone.locator("details button").first.click()
        phone.wait_for_selector("#projects",state="hidden")
        phone.evaluate("vxDashboard()")
        phone.locator('[data-template="rules"]').click()
        phone.wait_for_timeout(600)
        tap(350,24)
        phone.wait_for_selector('#studio[data-playing="true"][data-build="ok"]',timeout=30000)
        phone.close()

    try:
        page.goto(f"http://127.0.0.1:{server.server_port}")
        page.wait_for_selector("canvas[data-ready]", timeout=45000)
        page.locator("canvas").focus()
        page.keyboard.press("F8", delay=50)
        page.wait_for_selector('canvas[data-playing="true"]', timeout=15000)
        page.wait_for_timeout(300)
        page.screenshot(path="target/snake.png")
        page.keyboard.down("d")
        page.wait_for_function("Number(document.querySelector('canvas').dataset.tick) > 18")
        page.keyboard.up("d")
        page.wait_for_function("window.hasSound", timeout=5000)
        for key in ["w", "a", "s"]:
            tick = int(page.locator("canvas").get_attribute("data-tick"))
            page.keyboard.press(key, delay=40)
            page.wait_for_function("t => Number(document.querySelector('canvas').dataset.tick) >= t+14", arg=tick, timeout=10000)
            assert page.locator("canvas").get_attribute("data-playing") == "true"
        page.keyboard.press("Escape")
        page.wait_for_selector('canvas[data-playing="false"]', timeout=15000)
        page.wait_for_timeout(400)
        page.screenshot(path="target/studio.png")
        page.mouse.click(420,24)
        page.wait_for_timeout(400)
        page.screenshot(path="target/tracker.png")
        page.evaluate("window.hasSound = false")
        page.keyboard.press("Space", delay=60)
        page.wait_for_function("window.hasSound", timeout=5000)
        page.keyboard.press("Space", delay=60)
        page.keyboard.press("z", delay=60)
        page.wait_for_selector('canvas[data-dirty="true"]', timeout=5000)
        page.keyboard.press("Control+z", delay=60)
        page.wait_for_selector('canvas[data-dirty="false"]', timeout=5000)
        page.mouse.click(196,24)
        page.wait_for_timeout(350)
        page.mouse.dblclick(64,140)
        page.wait_for_timeout(500)
        page.screenshot(path="target/voxels.png")
        # Recolor the visible model directly, then undo the edit.
        page.mouse.click(850, 431, delay=70)
        page.wait_for_selector('canvas[data-dirty="true"]', timeout=5000)
        page.keyboard.press("Control+z")
        page.wait_for_selector('canvas[data-dirty="false"]', timeout=5000)
        page.mouse.click(557, 81)
        page.wait_for_timeout(300)
        page.screenshot(path="target/depth.png")
        page.mouse.click(635, 81)
        page.mouse.move(815, 469)
        page.wait_for_timeout(300)
        page.screenshot(path="target/extrude.png")
        page.mouse.click(346, 26)
        page.wait_for_timeout(350)
        page.screenshot(path="target/code.png")
        def load_ts(source):
            page.locator('input[type=file]').set_input_files(
                {"name":"main.ts","mimeType":"text/plain","buffer":source.encode()})
            page.wait_for_timeout(350)
            page.keyboard.press("F8", delay=50)
        load_ts("export function update(): void { broken }")
        page.wait_for_selector('canvas[data-build="error"]',timeout=30000)
        page.wait_for_timeout(300)
        page.screenshot(path="target/diagnostic.png")
        load_ts('import { player } from "./vox";\nexport function update(): void { player.move(); player.follow(); }')
        page.wait_for_selector('canvas[data-playing="true"][data-build="ok"]',timeout=30000)
        page.wait_for_function("Number(document.querySelector('canvas').dataset.tick) > 3")
        page.keyboard.press("Escape")
        page.wait_for_selector('canvas[data-playing="false"]')
        load_ts(Path("examples/target.ts").read_text())
        page.wait_for_selector('canvas[data-playing="true"][data-build="ok"]',timeout=30000)
        page.evaluate("window.hasSound = false")
        page.keyboard.press("k", delay=50)
        tick = int(page.locator("canvas").get_attribute("data-tick"))
        page.wait_for_function("t => Number(document.querySelector('canvas').dataset.tick) >= t+26", arg=tick)
        page.screenshot(path="target/impact.png")
        page.wait_for_function("window.hasSound", timeout=5000)
        mobile()
        assert not errors, errors
    finally:
        if not page.is_closed():
            print(page.locator("header").inner_text(), errors)
            page.screenshot(path="target/final.png",timeout=5000)
        browser.close()
