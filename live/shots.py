"""A picture of each dashboard, signed in as Grafana's administrator, with the panels that say they hold nothing."""
import json, pathlib, re, sys

from playwright.sync_api import sync_playwright

HERE = pathlib.Path("/shots"); BASE = sys.argv[1]
failed = False
with sync_playwright() as play:
    browser = play.chromium.launch()
    context = browser.new_context(viewport={"width": 1600, "height": 1200}, color_scheme="dark")
    answer = context.request.post(f"{BASE}/login", data={"user": "admin", "password": (HERE / "signing").read_text()})
    if not answer.ok:
        sys.exit(f"signing in answered {answer.status}")
    for board in json.loads((HERE / "boards.json").read_text()):
        page = context.new_page()
        try:
            page.goto(f"{BASE}{board['url']}?from=now-15m&to=now&kiosk", wait_until="domcontentloaded", timeout=120000)
            page.wait_for_selector("[data-testid*='Panel header'], [data-testid*='panel content']", timeout=120000)
            page.wait_for_timeout(8000)
            height = page.evaluate("Math.max(...[...document.querySelectorAll('*')].map(e => e.scrollHeight))")
            page.set_viewport_size({"width": 1600, "height": min(max(height, 1200), 8000)})
            page.wait_for_timeout(8000)
            print(f"{board['title']}: {page.get_by_text('No data', exact=True).count()} panels say 'No data'")
            page.screenshot(path=HERE / (re.sub(r"[^a-z0-9]+", "-", board["title"].lower()).strip("-") + ".png"), full_page=True)
        except Exception as why:
            failed = True
            print(f"{board['title']}: no picture, {type(why).__name__}: {str(why)[:300]}")
        page.close()
    browser.close()
sys.exit(failed)
