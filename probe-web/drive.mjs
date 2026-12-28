import { chromium } from "@playwright/test";
import { appendFileSync, writeFileSync, mkdirSync } from "node:fs";
import { execFileSync } from "node:child_process";
const { AT, TOKEN, PASSWORD, DATA, OUT, BIN } = process.env;
mkdirSync(`${OUT}/shots`, { recursive: true });
const hush = (s) => String(s).replaceAll(TOKEN, "<token>").replaceAll(PASSWORD, "<password>");
let at = "start";
const say = (kind, what) => { const l = `[${at}] ${kind}: ${hush(what).slice(0, 700)}\n`; appendFileSync(`${OUT}/found.txt`, l); process.stdout.write(l); };
const cli = (...a) => { try { return execFileSync(BIN, a, { encoding: "utf8", timeout: 600000, stdio: ["ignore", "pipe", "pipe"] }); } catch (e) { say("CLI", `${a.join(" ")} -> ${e.status} ${e.stdout} ${e.stderr}`); return e.stdout ?? ""; } };
function agreed(...a) {
  const said = cli(...a, "--json"); const offer = /"offer":\s*"([^"]+)"/.exec(said)?.[1];
  return offer === undefined ? said : cli(...a, "--json", "--offer", offer);
}
const browser = await chromium.launch();
async function fresh() {
  const context = await browser.newContext({ viewport: { width: 1280, height: 1600 } });
  await context.addInitScript(() => addEventListener("securitypolicyviolation", (e) => console.error(`CSP ${e.violatedDirective} ${e.blockedURI} ${e.sourceFile}`)));
  const page = await context.newPage();
  page.on("console", (m) => { if (["error", "warning"].includes(m.type())) say(`console.${m.type()}`, `${m.text()} @ ${m.location().url}`); });
  page.on("pageerror", (e) => say("PAGEERROR", e.stack ?? e));
  page.on("requestfailed", (r) => say("requestfailed", `${r.method()} ${r.url()} ${r.failure()?.errorText}`));
  page.on("response", async (r) => { if (r.status() >= 400) say("HTTP", `${r.status()} ${r.request().method()} ${r.url()} ${(await r.text().catch(() => "")).slice(0, 400)}`); });
  page.on("request", (r) => { if (!r.url().startsWith(AT) && !r.url().startsWith("data:") && !r.url().startsWith("blob:")) say("OTHER ORIGIN", r.url()); });
  return page;
}
let n = 0;
async function shot(page, name) {
  n += 1; const id = `${String(n).padStart(3, "0")}-${name}`;
  await page.screenshot({ path: `${OUT}/shots/${id}.png`, fullPage: true }).catch((e) => say("shot", e));
  writeFileSync(`${OUT}/shots/${id}.txt`, hush(await page.locator("body").innerText().catch(() => "")));
}
const act = (page, name) => page.getByRole("button", { name, exact: true }).first();
async function press(page, name) { await act(page, name).click({ timeout: 20000 }); }

async function phase(name, run) { at = name; try { await run(); } catch (e) { say("DRIVER", e.stack ?? e); } }
const page = await fresh();
await phase("served", async () => {
  for (const p of ["/", "/.git", "/.gitattributes", "/assets", "/assets/", "/app.json", "/nothing.js", "/checks", "/api/nothing", "/../app.json", "/%2e%2e/app.json"]) {
    const r = await fetch(AT + p); say("served", `${p} ${r.status} ${r.headers.get("content-type")} cache=${r.headers.get("cache-control")} ${(await r.text()).slice(0, 60).replaceAll("\n", " ")}`);
  }
  const r = await fetch(AT + "/"); say("headers", JSON.stringify(Object.fromEntries(r.headers)));
});
await phase("door", async () => {
  await page.goto(AT); await page.waitForLoadState("networkidle"); await shot(page, "door");
  await page.getByLabel("Your password").fill("not it"); await press(page, "Sign in"); await page.waitForTimeout(3000); await shot(page, "door-wrong");
  await page.getByLabel("Your password").fill(PASSWORD); await press(page, "Sign in"); await page.waitForTimeout(3000); await shot(page, "signed-in");
});
await phase("wizard", async () => {
  for (let i = 0; i < 30; i += 1) {
    const h = (await page.locator("h2").first().innerText({ timeout: 20000 })).trim(); say("step", h);
    await shot(page, `wizard-${h.replaceAll(/\W+/g, "-")}`);
    if (h === "Setup written") break;
    if (h === "Download services") { await page.getByRole("button", { name: "Usenet" }).click(); await page.getByRole("button", { name: "Torrents" }).click(); }
    if (h === "The tunnel") { await page.getByRole("radio", { name: "Go without" }).click(); await page.getByRole("button", { name: "I understand" }).click(); }
    if (h === "Data folder") await page.getByLabel("Folder path").fill(DATA);
    if (h === "Service user") { await page.getByLabel("User number").fill(String(process.getuid())); await page.getByLabel("Group number").fill(String(process.getgid())); }
    if (h === "Household") await page.getByRole("radio", { name: "Others too" }).click();
    if (h === "Starting up") await page.getByRole("button", { name: "Start on boot" }).click();
    if (h === "Review") await press(page, "Write setup");
    else if (h === "Indexer" || h === "Usenet provider") await press(page, "None yet");
    else await press(page, "Continue");
    await page.waitForFunction((was) => { const now = document.querySelector("h2")?.textContent?.trim(); return now !== undefined && now !== was; }, h, { timeout: 120000 }).catch(() => say("STUCK", h));
  }
});
await phase("household address", async () => {
  agreed("settings", "set", "LAN_HOST=172.17.0.1"); agreed("config", "set", "LAN_BIND", "172.17.0.1", "--confirm");
});
await phase("start", async () => {
  await press(page, "Start the stack"); await page.waitForTimeout(20000); await shot(page, "start-asked");
  const until = Date.now() + 5 * 60000;
  while (Date.now() < until && !(await act(page, "Connect services").getAttribute("aria-disabled").then((v) => v === "false"))) await page.waitForTimeout(5000);
  await shot(page, "start-answered");
  say("written screen", (await page.locator(".records").innerText()).slice(0, 1500));
  say("containers", execFileSync("docker", ["ps", "-a", "--format", "{{.Names}} {{.Status}}"], { encoding: "utf8" }) || "none");
});
await phase("console", async () => {
  await press(page, "Open the console"); await page.waitForTimeout(5000); await shot(page, "console");
});
const PLACES = ["/", "/checks", "/storage", "/logs", "/requests", "/settings", "/metrics/stack", "/metrics/nothing"];
async function tour(label) {
  for (const p of PLACES) await phase(`${label} ${p}`, async () => {
    await page.goto(AT + p); await page.waitForTimeout(8000);
    for (const d of await page.locator("details:not([open]) > summary").all()) await d.click({ timeout: 2000 }).catch(() => {});
    await page.waitForTimeout(2000); await shot(page, `${label}${p.replaceAll("/", "-")}`);
    say("buttons", (await page.getByRole("button").allInnerTexts()).map((s) => s.trim()).filter(Boolean).join(" | "));
  });
}
await tour("before");
const docker = (...a) => { try { return execFileSync("docker", a, { encoding: "utf8" }); } catch (e) { return String(e.stderr ?? e); } };
await phase("start from the overview", async () => {
  await page.goto(AT); await page.waitForTimeout(6000);
  await press(page, "Start your whole stack");
  await page.getByRole("button", { name: "Yes, install", exact: true }).waitFor({ timeout: 120000 }); await shot(page, "overview-offer");
  for (const b of await page.locator(".parts button").all()) await b.click();
  await shot(page, "overview-approved");
  await press(page, "Yes, install");
  const until = Date.now() + 35 * 60000; let last = "";
  while (Date.now() < until) {
    await page.waitForTimeout(15000);
    const now = await page.locator(".asked").first().innerText().catch(() => "");
    if (now !== last) { last = now; say("records", now.slice(0, 500).replaceAll("\n", " / ")); }
    if (/Finished|Refused|stopped short|Ended early|Lost track|forgotten/i.test(now)) break;
  }
  await shot(page, "overview-started");
  say("containers", docker("ps", "-a", "--format", "{{.Names}} {{.Status}}"));
});
await phase("connect", async () => {
  await page.goto(AT); await page.waitForTimeout(6000); await press(page, "Wire your programs to each other");
  const until = Date.now() + 15 * 60000;
  while (Date.now() < until) { await page.waitForTimeout(10000); if (/Finished|Refused|stopped short|Ended early|Lost track|forgotten/i.test(await page.locator(".asked").first().innerText())) break; }
  await shot(page, "seeded");
});
await tour("after");
await phase("invite", async () => {
  say("invite", cli("invite", "ann", "--json"));
  say("clients", cli("clients", "--json").slice(0, 600));
  say("doctor", (cli("doctor") || "").slice(-3000));
});
await browser.close();
