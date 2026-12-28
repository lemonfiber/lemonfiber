import { chromium } from "@playwright/test";
import { appendFileSync, writeFileSync, mkdirSync } from "node:fs";
import { execFileSync } from "node:child_process";
const HEADER = process.env.TOKEN_HEADER ?? "x-lemonfiber-token";
const { AT, TOKEN, PASSWORD, DATA, OUT, BIN } = process.env;
mkdirSync(`${OUT}/shots`, { recursive: true });
const hush = (s) => String(s).replaceAll(TOKEN, "<token>").replaceAll(PASSWORD, "<password>");
let at = "start", faults = 0;
const FAULTS = new Set(["console.error", "console.warning", "PAGEERROR", "requestfailed", "HTTP", "OTHER ORIGIN", "DUPLICATE", "DRIVER", "STUCK"]);
const say = (kind, what) => { if (FAULTS.has(kind) && !allowed(`${at} ${kind} ${what}`)) { faults += 1; kind = `FAULT ${kind}`; } const l = `[${at}] ${kind}: ${hush(what).slice(0, 700)}\n`; appendFileSync(`${OUT}/found.txt`, l); process.stdout.write(l); };
const cli = (...a) => { try { return execFileSync(BIN, a, { encoding: "utf8", timeout: 600000, stdio: ["ignore", "pipe", "pipe"] }); } catch (e) { say("CLI", `${a.join(" ")} -> ${e.status} ${e.stdout} ${e.stderr}`); return e.stdout ?? ""; } };
function agreed(...a) {
  const said = cli(...a, "--json"); const offer = /"offer":\s*"([^"]+)"/.exec(said)?.[1];
  return offer === undefined ? said : cli(...a, "--json", "--offer", offer);
}
const HOUSE = "house.test", LAN = process.env.LAN ?? "172.17.0.1";
const browser = await chromium.launch({ channel: "chrome", args: [`--host-resolver-rules=MAP *.${HOUSE} ${LAN}`, "--autoplay-policy=no-user-gesture-required"] });
const expected = [];
const allowed = (line) => expected.some((one) => one.test(line));
async function fresh() {
  const context = await browser.newContext({ viewport: { width: 1280, height: 1600 }, ignoreHTTPSErrors: true });
  await context.addInitScript(() => addEventListener("securitypolicyviolation", (e) => console.error(`CSP ${e.violatedDirective} ${e.blockedURI} ${e.sourceFile}`)));
  const page = await context.newPage();
  page.on("console", (m) => { if (["error", "warning"].includes(m.type())) say(`console.${m.type()}`, `${m.text()} @ ${m.location().url}`); });
  page.on("pageerror", (e) => say("PAGEERROR", e.stack ?? e));
  page.on("requestfailed", (r) => r.failure()?.errorText === "net::ERR_ABORTED" ? undefined : say("requestfailed", `${r.method()} ${r.url()} ${r.failure()?.errorText}`));
  page.on("response", async (r) => { if (r.status() >= 400) say("HTTP", `${r.status()} ${r.request().method()} ${r.url()} ${(await r.text().catch(() => "")).slice(0, 400)}`); });
  page.on("request", (r) => { if (!r.url().startsWith(AT) && !new URL(r.url()).hostname.endsWith(HOUSE) && !r.url().startsWith("data:") && !r.url().startsWith("blob:")) say("OTHER ORIGIN", r.url()); });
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
expected.push(/^door (HTTP|console\.error).*(401)/, /metrics\/nothing/, /METRICS-1|metrics\/dashboards\/stack/);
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

const docker = (...a) => { try { return execFileSync("docker", a, { encoding: "utf8" }); } catch (e) { return String(e.stderr ?? e); } };
const ENDED = /FINISHED|REFUSED|STOPPED SHORT|ENDED EARLY|LOST TRACK|FORGOTTEN/i;
async function settle(page, where, minutes) {
  const until = Date.now() + minutes * 60000; let last = "";
  while (Date.now() < until) {
    await page.waitForTimeout(10000);
    const now = await page.locator(where).first().innerText().catch(() => "");
    const line = now.split("\n").filter(Boolean).slice(0, 3).join(" / ");
    if (line !== last) { last = line; say("record", line); }
    if (ENDED.test(now)) return now;
  }
  return "never ended";
}
async function agree(page) {
  const yes = act(page, "Yes, install");
  await yes.waitFor({ timeout: 120000 }); await shot(page, "offer");
  for (const b of await page.locator(".parts button").all()) await b.click();
  await yes.click();
}
await phase("household address", async () => {
  say("cli", String(agreed("settings", "set", `lan-host=${LAN}`)).slice(0, 300));
  say("cli", String(cli("config", "set", "LAN_BIND", LAN, "--confirm")).slice(0, 300));
  say("cli", String(cli("config", "set", "DOMAIN", HOUSE, "--confirm")).slice(0, 500));
});
await phase("start", async () => {
  await press(page, "Start the stack"); await page.waitForTimeout(15000); await shot(page, "start-asked");
  if (await act(page, "Yes, install").count() === 0) {
    say("DRIVER", `the wizard asked no yes: ${(await page.locator(".records").innerText()).slice(0, 300)}`);
    await press(page, "Open the console"); await page.waitForTimeout(4000); await press(page, "Start your whole stack");
  }
  await agree(page);
  const wizard = await page.locator(".records").count() > 0;
  say("came to", (await settle(page, wizard ? ".records" : ".asked", 40)).slice(0, 1500));
  await shot(page, "started"); say("containers", docker("ps", "-a", "--format", "{{.Names}} {{.Status}}"));
  if (wizard) { await press(page, "Connect services"); await page.waitForTimeout(5000); say("connect", (await settle(page, ".records", 15)).slice(0, 1500)); await shot(page, "connected"); await press(page, "Open the console"); }
  else { await press(page, "Wire your programs to each other"); await page.waitForTimeout(5000); say("connect", (await settle(page, ".asked", 15)).slice(0, 1500)); }
});
const PLACES = ["/", "/checks", "/storage", "/logs", "/requests", "/settings", "/metrics/stack", "/metrics/nothing"];
async function look(page, path, name) {
  await page.goto(AT + path); await page.waitForTimeout(12000);
  for (const d of await page.locator("details:not([open]) > summary").all()) await d.click({ timeout: 2000 }).catch(() => {});
  for (const b of await page.getByRole("button", { name: /^Show all/ }).all()) await b.click({ timeout: 2000 }).catch(() => {});
  await page.waitForTimeout(1500); await shot(page, name);
  if (await page.locator("main, h1, h2").count() === 0) say("DRIVER", "the page drew nothing");
}
for (const p of PLACES) await phase(`operator ${p}`, () => look(page, p, `operator${p.replaceAll("/", "-")}`));
await phase("what the core lists", async () => {
  const names = ["service", "check", "id", "name", "key", "setting", "secret", "plugin", "capability", "reference", "setting"];
  for (const path of ["status", "services", "forms", "checks", "storage", "requests", "held", "playing", "hosting", "front-door", "stack", "notify", "news", "stuck", "automations", "subtitles", "cross-seed", "announce", "cleanup", "metrics", "boot", "watcher", "queue", "config", "quality", "explain", "backups", "outbound", "provenance", "catalogue", "stored", "uninstall?tier=everything", "space", "bandwidth", "clients", "alerts", "credentials", "history", "update", "plugins", "plugins/catalogue", "wiring", "settings", "settled", "in-flight"]) {
    const r = await fetch(`${AT}/api/${path}`, { headers: { [HEADER]: TOKEN } }); const text = await r.text();
    if (!r.ok) { say("read", `${path} ${r.status} ${text.slice(0, 200)}`); continue; }
    const walk = (node, where) => {
      if (Array.isArray(node)) {
        for (const key of names) {
          const held = node.map((one) => one?.[key]).filter((one) => typeof one === "string");
          const twice = held.filter((one, i) => held.indexOf(one) !== i);
          if (held.length === node.length && twice.length > 0) say("same", `${path} ${where} by ${key}: ${[...new Set(twice)].slice(0, 4).join(", ")} e.g. ${JSON.stringify(node.filter((one) => one[key] === twice[0])).slice(0, 500)}`);
        }
        node.forEach((one) => walk(one, `${where}[]`));
      } else if (node !== null && typeof node === "object") for (const [k, v] of Object.entries(node)) walk(v, `${where}.${k}`);
    };
    walk(JSON.parse(text).data, "");
  }
});
let person;
await phase("a film", async () => {
  const name = "Drive Fixture (2026)";
  say("ffmpeg", docker("exec", "lemonfiber-jellyfin-1", "/usr/lib/jellyfin-ffmpeg/ffmpeg", "-loglevel", "error", "-y", "-f", "lavfi", "-i", "testsrc2=size=640x360:rate=24:duration=60", "-f", "lavfi", "-i", "sine=duration=60", "-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p", "-c:a", "aac", "/tmp/film.mp4"));
  mkdirSync(`${DATA}/media/movies/${name}`, { recursive: true });
  say("copied", docker("cp", "lemonfiber-jellyfin-1:/tmp/film.mp4", `${DATA}/media/movies/${name}/${name}.mp4`));
  for (let i = 0; i < 10; i += 1) { cli("walkthrough", "Drive Fixture"); if (cli("held", "--defaults", "--json").includes("Drive Fixture")) break; await page.waitForTimeout(15000); }
  say("held", cli("held", "--defaults", "--json").slice(0, 400)); say("front door", cli("front-door", "--json").slice(0, 700));
});
await phase("inviting from the page", async () => {
  await look(page, "/requests", "before-invite");
  await press(page, "Offer an account"); await page.waitForTimeout(1500); await shot(page, "invite-form");
  await page.getByLabel(/name/i).first().fill("ann"); await press(page, "Preview the offer"); await page.waitForTimeout(8000); await shot(page, "invite-read");
  await press(page, "Offer to ann"); await page.waitForTimeout(15000); await shot(page, "invited");
  const said = JSON.parse(cli("invite", "ann", "--json") || "{}").data ?? {}; say("invited", JSON.stringify({ ...said, join: said.join ? "<a link>" : null }).slice(0, 600));
  const jelly = new URL(said.address).origin, auth = 'MediaBrowser Client="drive", Device="drive", DeviceId="drive0001", Version="1"';
  const inn = await fetch(`${jelly}/Users/AuthenticateByName`, { method: "POST", headers: { "content-type": "application/json", authorization: auth }, body: JSON.stringify({ Username: "ann", Pw: "" }) });
  say("claimed", `${inn.status}`); const { AccessToken, User } = await inn.json();
  const set = await fetch(`${jelly}/Users/Password?userId=${User.Id}`, { method: "POST", headers: { "content-type": "application/json", authorization: `${auth}, Token="${AccessToken}"` }, body: JSON.stringify({ CurrentPw: "", NewPw: PASSWORD }) });
  say("password", `${set.status}`);
});
await phase("member signs in", async () => {
  person = await fresh(); await person.goto(AT); await person.waitForLoadState("networkidle");
  await person.getByLabel("Your name").fill("ann"); await person.getByLabel("Your password").fill(PASSWORD); await press(person, "Sign in"); await person.waitForTimeout(8000); await shot(person, "member");
});
expected.push(/member \/(checks|storage|logs|settings)/);
for (const p of ["/", "/held", "/find", ...PLACES.slice(1)]) await phase(`member ${p}`, () => look(person, p, `member${p.replaceAll("/", "-")}`));
await phase("member searches", async () => {
  await look(person, "/find", "find"); await person.getByRole("searchbox").fill("Big Buck Bunny"); await person.keyboard.press("Enter"); await person.waitForTimeout(15000); await shot(person, "found");
});
await phase("member plays", async () => {
  await look(person, "/held", "shelf"); await person.getByText("Drive Fixture").first().click(); await person.waitForTimeout(4000); await shot(person, "title");
  await act(person, "Play").click(); await person.waitForTimeout(25000); await shot(person, "playing");
  const v = await person.evaluate(() => { const one = document.querySelector("video"); return one === null ? null : { t: one.currentTime, ready: one.readyState, error: one.error?.message ?? null }; });
  say("video", JSON.stringify(v)); if (v === null || v.t < 1) say("DRIVER", `nothing played: ${(await person.locator("dialog").innerText().catch(() => "")).slice(0, 300)}`);
  await person.keyboard.press("Escape");
});
await phase("signing out", async () => {
  for (const one of [person, page]) { await one.goto(AT); await one.waitForTimeout(3000); await press(one, "Sign out"); await one.getByText("You signed out.").waitFor({ timeout: 20000 }); await shot(one, "signed-out"); }
});
await browser.close();
console.log(`${faults} faults`);
process.exit(faults === 0 ? 0 : 1);
