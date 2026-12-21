"""Run in CI with the locally built Pages directory served on loopback."""
from threading import Thread
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from functools import partial
from playwright.sync_api import sync_playwright

server = ThreadingHTTPServer(("127.0.0.1", 0), partial(SimpleHTTPRequestHandler, directory="target/site"))
Thread(target=server.serve_forever, daemon=True).start()
with sync_playwright() as pw:
    browser = pw.chromium.launch(args=["--enable-unsafe-swiftshader"])
    page = browser.new_page(viewport={"width": 1280, "height": 800})
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.on("console", lambda msg: print(msg.type, msg.text[:800]))
    try:
        page.goto(f"http://127.0.0.1:{server.server_port}")
        page.wait_for_selector("canvas[data-ready]", timeout=45000)
        page.locator("canvas").focus()
        page.keyboard.press("F8", delay=50)
        page.wait_for_selector('canvas[data-playing="true"]', timeout=15000)
        page.keyboard.down("d")
        page.wait_for_function("Number(document.querySelector('canvas').dataset.tick) > 18")
        page.keyboard.up("d")
        page.keyboard.press("k")
        page.keyboard.press("Escape")
        page.wait_for_selector('canvas[data-playing="false"]', timeout=15000)
        assert not errors, errors
    finally:
        if not page.is_closed():
            print(page.locator("header").inner_text(), errors)
            page.screenshot(path="target/studio.png",timeout=5000)
        browser.close()
