import { chromium } from "@playwright/test";
import { appendFileSync, writeFileSync, mkdirSync, readFileSync, existsSync, readdirSync, chmodSync, renameSync } from "node:fs";
import { execFileSync, spawnSync, spawn } from "node:child_process";
const HEADER = process.env.TOKEN_HEADER ?? "x-lemonfiber-token";
const { AT, TOKEN, PASSWORD, DATA, OUT, BIN } = process.env;
mkdirSync(`${OUT}/shots`, { recursive: true });
const hush = (s) => String(s).replaceAll(TOKEN, "<token>").replaceAll(PASSWORD, "<password>").replaceAll([...PASSWORD].reverse().join(""), "<theirs>");
let at = "start", faults = 0;
const FAULTS = new Set(["console.error", "console.warning", "PAGEERROR", "requestfailed", "HTTP", "OTHER ORIGIN", "DUPLICATE", "DRIVER", "STUCK", "UNDRAWN", "MISSING"]);
const say = (kind, what) => { if (FAULTS.has(kind) && !allowed(`${at} ${kind} ${what}`)) { faults += 1; kind = `FAULT ${kind}`; } const l = `[${at}] ${kind}: ${hush(what).slice(0, /^(log|from |container|event|8096)/.test(kind) ? 9000 : 700)}\n`; appendFileSync(`${OUT}/found.txt`, l); process.stdout.write(l); };
const cli = (...a) => { try { return execFileSync(BIN, a, { encoding: "utf8", timeout: 600000, stdio: ["ignore", "pipe", "pipe"] }); } catch (e) { say("CLI", `${a.join(" ")} -> ${e.status} ${e.stdout} ${e.stderr}`); return e.stdout ?? ""; } };
function agreed(...a) {
  const said = cli(...a, "--json"); const offer = /"(?:offer|agreement)":\s*"([^"]+)"/.exec(said)?.[1];
  return offer === undefined ? said : cli(...a, "--json", "--offer", offer);
}
const HOUSE = "house.home.arpa", LAN = process.env.LAN ?? "172.17.0.1";
const browser = await chromium.launch({ channel: "chrome", args: [`--host-resolver-rules=MAP *.${HOUSE} ${LAN}`, "--autoplay-policy=no-user-gesture-required"] });
const POSTER = /^[^?]*\/api\/(askable|requests)\/[^/?]+\/poster(\?|$)/, blank = new Set(), unpictured = [];
const expected = [], streamed = new Map();
const allowed = (line) => expected.some((one) => one.test(line));
async function fresh() {
  const context = await browser.newContext({ viewport: { width: 1280, height: 1600 }, ignoreHTTPSErrors: true });
  await context.addInitScript(() => addEventListener("securitypolicyviolation", (e) => console.error(`CSP ${e.violatedDirective} ${e.blockedURI} ${e.sourceFile}`)));
  const page = await context.newPage();
  page.on("console", (m) => { if (["error", "warning"].includes(m.type())) { const where = m.location().url; if (POSTER.test(where) && m.text().includes("404")) return void unpictured.push([at, where]); say(`console.${m.type()}`, `${m.text()} @ ${m.location().url}`); } });
  page.on("pageerror", (e) => say("PAGEERROR", e.stack ?? e));
  page.on("requestfailed", (r) => r.failure()?.errorText === "net::ERR_ABORTED" ? undefined : say("requestfailed", `${r.method()} ${r.url()} ${r.failure()?.errorText}`));
  page.on("response", async (r) => {
    const url = r.url(), when = at;
    if (/\/api\/actions\/(play|tune)$/.test(url)) say("unlocated", JSON.stringify((await r.json().catch(() => ({}))).data?.unlocated ?? null));
    if (at === "member plays" && !url.startsWith(AT)) { const one = new URL(url), of = `${one.origin} ${/\.(m3u8|ts|m4s|mp4|aac)$/.exec(one.pathname)?.[1] ?? "other"} ${r.status()} ${r.headers()["content-type"] ?? ""}`; streamed.set(of, (streamed.get(of) ?? 0) + 1); }
    if (r.status() < 400) return;
    const said = await r.text().catch(() => "");
    if (r.status() === 404 && r.request().method() === "GET" && POSTER.test(url) && JSON.parse(said || "{}").data?.code === "WISH-13") { blank.add(url); return say("no picture", url); }
    say("HTTP", `${r.status()} ${r.request().method()} ${url} (${when}) ${said.slice(0, 400)}`);
  });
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

const docker = (...a) => { const r = spawnSync("docker", a, { encoding: "utf8" }); return `${r.stdout}${r.stderr}`; };
const ENDED = /FINISHED|REFUSED|STOPPED SHORT|ENDED EARLY|LOST TRACK|FORGOTTEN/i;
async function settle(page, where, minutes) {
  const until = Date.now() + minutes * 60000; let last = "";
  while (Date.now() < until) {
    await page.waitForTimeout(10000);
    const now = await page.locator(where).first().innerText().catch(() => "");
    const line = now.split("\n").filter(Boolean).slice(0, 3).join(" / ");
    if (line !== last) { last = line; say("record", line); }
    if (ENDED.test(line)) return now;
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
  const made = JSON.parse(agreed("settings", "set", `lan-host=${LAN}`, `domain=${HOUSE}`) || "{}").data?.change;
  if (made?.applied !== true) say("DRIVER", `the household address was not recorded: ${JSON.stringify(made ?? null).slice(0, 400)}`);
  cli("config", "set", "LAN_BIND", LAN, "--confirm");
});
const watching = spawn("node", ["watch.mjs"], { env: { ...process.env, OUT, LAN }, stdio: "ignore" });
function unmade(said) {
  if (!said.includes("Not connected yet:")) say("DRIVER", `setup did not name a connection it left to be made: ${said.slice(0, 300)}`);
}
await phase("start", async () => {
  await press(page, "Start the stack");
  await agree(page);
  const wizard = await page.locator(".records").count() > 0;
  say("came to", (await settle(page, wizard ? ".records" : ".asked", 40)).slice(0, 1500));
  await shot(page, "started"); say("containers", docker("ps", "-a", "--format", "{{.Names}} {{.Status}}"));
  if (wizard) { await press(page, "Connect services"); await page.waitForTimeout(5000); const said = await settle(page, ".records", 15); say("connect", said.slice(0, 1500)); await shot(page, "connected"); unmade(said); await press(page, "Open the console"); }
  else { await press(page, "Wire your programs to each other"); await page.waitForTimeout(5000); say("connect", (await settle(page, ".asked", 15)).slice(0, 1500)); }
});
const PLACES = ["/", "/checks", "/storage", "/logs", "/requests", "/settings", "/metrics/stack", "/metrics/nothing"];
const UNDRAWN = "This part of the page could not be drawn.";
async function whole(page) {
  for (let i = 0; i < 6 && await page.locator(".skel").count() > 0; i += 1) await page.waitForTimeout(5000);
  const under = (one) => one.evaluate((node) => node.closest("section")?.querySelector("h1, h2, h3")?.textContent?.trim() ?? "no heading");
  for (const one of await page.getByText(UNDRAWN).all()) say("UNDRAWN", await under(one));
  for (const one of await page.locator(".skel").all()) say("STUCK", `still waiting: ${await under(one)}`);
  say("panels", (await page.locator("main section h2").allInnerTexts()).join(" | "));
}
async function read(path) { return (await (await fetch(`${AT}/api/${path}`, { headers: { [HEADER]: TOKEN } })).json()).data; }
const holds = async (page, what, wanted) => {
  const text = (await page.locator("main").innerText()).toLowerCase(), all = [...new Set(wanted)];
  const gone = all.filter((one) => !text.includes(one.toLowerCase()));
  if (all.length === 0) say("MISSING", `the API gave no ${what} to look for`);
  else if (gone.length > 0) say("MISSING", `${gone.length} of ${all.length} ${what}: ${gone.slice(0, 8).join(", ")}`);
  else say("shown", `all ${all.length} ${what}`);
};
async function look(page, path, name) {
  await page.goto(AT + path); await page.waitForTimeout(12000);
  for (const d of await page.locator("details:not([open]) > summary").all()) await d.click({ timeout: 2000 }).catch(() => {});
  const more = page.getByRole("button", { name: /^Show all/ });
  for (let i = 0; i < 80 && await more.count() > 0; i += 1) await more.first().click({ timeout: 2000 }).catch(() => {});
  await page.waitForTimeout(1500); await shot(page, name);
  if (await page.locator("main, h1, h2").count() === 0) say("DRIVER", "the page drew nothing");
  await whole(page);
}
for (const p of PLACES) await phase(`operator ${p}`, () => look(page, p, `operator${p.replaceAll("/", "-")}`));
await phase("operator / holds its data", async () => {
  await look(page, "/", "whole-overview");
  await holds(page, "waiting services", (await read("status")).waiting.map((one) => one.service));
});
await phase("operator /checks holds its data", async () => {
  await look(page, "/checks", "whole-checks");
  const wrong = (await read("checks")).findings.filter((one) => one.verdict.outcome !== "pass");
  await holds(page, "findings that are not a pass", wrong.map((one) => one.title));
  await holds(page, "warnings", wrong.filter((one) => one.verdict.outcome === "warn").map((one) => one.verdict.summary));
});
await phase("operator /settings holds its data", async () => {
  await look(page, "/settings", "whole-settings");
  const settings = await read("settings");
  await holds(page, "waiting services", settings.waiting.map((one) => one.service));
  await holds(page, "settings", settings.settings.map((one) => one.name));
});
await phase("keeping the guard running", async () => {
  const rehearse = async (body) => {
    const r = await fetch(`${AT}/api/actions/hosting-install`, { method: "POST", headers: { [HEADER]: TOKEN, "content-type": "application/json" }, body: JSON.stringify({ ...body, dry_run: true }) });
    let said = await r.json();
    for (let i = 0; i < 20 && said.data?.job !== undefined; i += 1) { await page.waitForTimeout(1000); said = await (await fetch(`${AT}/api/jobs/${said.data.job}`, { headers: { [HEADER]: TOKEN } })).json(); }
    return JSON.stringify(said.kind === "error" ? [said.data.code, said.data.summary] : said.data?.changed ?? said).slice(0, 500);
  };
  say("with no forms", await rehearse({ kept: "watch" }));
  say("with a form", await rehearse({ kept: "watch", forms: ["library"] }));
});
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
const ADMIN = process.env.MEDIA_ADMIN ?? "admin", JELLY = `http://${LAN}:8096`, THEIRS = `m-${PASSWORD.split("").reverse().join("")}`;
const CLIENT = 'MediaBrowser Client="drive", Device="drive", DeviceId="drive0001", Version="1"';
const asked = (path, token, method = "GET", body = undefined) => fetch(JELLY + path, { method, headers: { "content-type": "application/json", authorization: `${CLIENT}, Token="${token}"` }, ...(body === undefined ? {} : { body: JSON.stringify(body) }) });
async function signed(name, secret) {
  const r = await fetch(`${JELLY}/Users/AuthenticateByName`, { method: "POST", headers: { "content-type": "application/json", authorization: CLIENT }, body: JSON.stringify({ Username: name, Pw: secret }) });
  if (!r.ok) { say("DRIVER", `the media server refused ${name}: ${r.status}`); return undefined; }
  const { AccessToken, User } = await r.json(); signed.id = User.Id; return AccessToken;
}
const DOOR = "lemonfiber-door-1", MEDIA = "lemonfiber-jellyfin-1", ADAPTER = "lemonfiber-jellyfin-adapter-1";
const kept = (name) => (existsSync(`${OUT}/${name}`) ? readFileSync(`${OUT}/${name}`, "utf8").trim().split("\n") : []);
const front = () => fetch(`${JELLY}/System/Info/Public`, { signal: AbortSignal.timeout(20000) }).then((r) => String(r.status), (e) => String(e.cause?.code ?? e.name));
function timeline() {
  const runs = [];
  for (const line of kept("door.txt")) { const [at, said] = line.split(" "); const last = runs.at(-1); if (last?.said === said) { last.to = at; last.n += 1; } else runs.push({ said, from: at, to: at, n: 1 }); }
  for (const one of runs) say("8096", `${one.from} to ${one.to}: ${one.said} (${one.n} times)`);
  for (const line of kept("events.txt")) say("event", line);
}
function described(name) {
  say("container", docker("inspect", name, "--format", "{{.Name}} {{.State.Status}} started {{.State.StartedAt}} restarts {{.RestartCount}} image {{.Config.Image}} id {{.Image}} mode {{.HostConfig.NetworkMode}} readonly {{.HostConfig.ReadonlyRootfs}}{{range $k, $v := .NetworkSettings.Networks}} | {{$k}} ip={{$v.IPAddress}} aliases={{$v.Aliases}}{{end}}"));
}
function within(name, what) {
  const image = docker("inspect", MEDIA, "--format", "{{.Image}}").trim();
  say(`from ${what}`, docker("run", "--rm", "--network", `container:${name}`, "--entrypoint", "sh", image, "-c", "echo resolv: $(tr '\\n' ' ' < /etc/resolv.conf); echo jellyfin is: $(getent hosts jellyfin || echo unresolved); for u in http://jellyfin:8096 http://jellyfin-adapter:8080; do printf '%s ' $u; curl -sS -m 8 -o /dev/null -w '%{http_code} at %{remote_ip}\\n' $u/System/Info/Public 2>&1; done"));
}
async function ours() {
  const status = await read("status").catch(() => undefined);
  for (const one of (status?.services ?? []).filter((s) => /door|jellyfin/.test(s.id))) say("status says", JSON.stringify(one).slice(0, 400));
  say("status says", `overall ${status?.condition}`);
  const checks = JSON.parse(cli("doctor", "--json") || "{}").data;
  say("doctor says", `overall ${checks?.overall}`);
  for (const one of (checks?.findings ?? []).filter((f) => /door|jellyfin|media server|stream|household/i.test(JSON.stringify(f)))) say("doctor says", `${one.check} ${one.service ?? ""} ${one.verdict.outcome}: ${one.verdict.summary ?? one.verdict.note ?? one.verdict.reason ?? ""}`.slice(0, 400));
  const wired = await read("wiring").catch(() => undefined);
  for (const one of (wired?.wired ?? []).filter((w) => /guard|envelope|door|stream/i.test(JSON.stringify(w)))) say("wiring says", JSON.stringify(one).slice(0, 400));
}
async function evidence() {
  for (const one of [DOOR, MEDIA, ADAPTER]) described(one);
  say("door version", docker("run", "--rm", docker("inspect", DOOR, "--format", "{{.Image}}").trim(), "version"));
  say("labels", docker("inspect", DOOR, "--format", "{{json .Config.Labels}}").slice(0, 900));
  say("in the media server itself", docker("exec", MEDIA, "curl", "-sS", "-m", "8", "-o", "/dev/null", "-w", "%{http_code}", "http://127.0.0.1:8096/System/Info/Public"));
  within(DOOR, "the door"); within(ADAPTER, "the adapter");
  await ours();
}
async function reached() {
  const until = Date.now() + 300000; let said = await front();
  if (said !== "200") { say("not reached yet", said); await ours(); }
  while (Date.now() < until && (said = await front()) !== "200") await page.waitForTimeout(5000);
  await evidence();
  if (said !== "200") {
    say("DRIVER", `the household's address did not reach the media server within five minutes: ${said}`);
    for (const one of [DOOR, MEDIA, ADAPTER]) say("log", docker("logs", "--timestamps", "--tail", "60", one));
  }
  timeline();
}
await phase("the media server answers", reached);
await phase("a film", async () => {
  const name = "Drive Fixture (2026)";
  say("ffmpeg", docker("exec", "lemonfiber-jellyfin-1", "/usr/lib/jellyfin-ffmpeg/ffmpeg", "-loglevel", "error", "-y", "-f", "lavfi", "-i", "testsrc2=size=640x360:rate=24:duration=60", "-f", "lavfi", "-i", "sine=duration=60", "-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p", "-c:a", "aac", "/tmp/film.mp4"));
  mkdirSync(`${DATA}/media/movies/${name}`, { recursive: true });
  say("copied", docker("cp", "lemonfiber-jellyfin-1:/tmp/film.mp4", `${DATA}/media/movies/${name}/${name}.mp4`));
  const shown = JSON.parse(cli("credentials", "--reveal", "IDENTITY_SOURCE_ADMIN_PASSWORD", "--confirm", "--json") || "{}").data ?? {};
  const secret = shown.value ?? shown.revealed?.value;
  if (typeof secret !== "string") return say("DRIVER", `the media server's password was not given: ${Object.keys(shown)}`);
  console.log(`::add-mask::${secret}`);
  const admin = await signed(ADMIN, secret);
  if (admin === undefined) return;
  const folders = await (await asked("/Library/VirtualFolders", admin)).json();
  say("libraries", JSON.stringify(folders.map((one) => [one.Name, one.Locations])));
  say("scan", (await asked("/Library/Refresh", admin, "POST")).status);
  for (let i = 0; i < 24; i += 1) {
    await page.waitForTimeout(5000);
    const found = await (await asked("/Items?recursive=true&includeItemTypes=Movie", admin)).json();
    if (found.TotalRecordCount > 0) return say("scanned", found.Items.map((one) => one.Name).join(", "));
  }
  say("DRIVER", "the library never held the film");
});
await phase("inviting from the page", async () => {
  await look(page, "/requests", "before-invite");
  await press(page, "Offer an account"); await page.waitForTimeout(1500); await shot(page, "invite-form");
  await page.getByLabel(/name/i).first().fill("ann"); await press(page, "Preview the offer"); await page.waitForTimeout(8000); await shot(page, "invite-read");
  await press(page, "Offer to ann"); await page.waitForTimeout(15000); await shot(page, "invited");
  const said = JSON.parse(cli("invite", "ann", "--json") || "{}").data ?? {}; say("invited", JSON.stringify({ ...said, join: said.join ? "<a link>" : null }).slice(0, 600));
  const token = await signed("ann", "");
  if (token === undefined) return;
  const set = await asked(`/Users/Password?userId=${signed.id}`, token, "POST", { CurrentPw: "", NewPw: THEIRS });
  if (!set.ok) say("DRIVER", `the member's password was refused: ${set.status}`);
});
expected.push(/^a refusal with two ways out (HTTP|console\.error)/);
await phase("a refusal with two ways out", async () => {
  await look(page, "/requests", "before-refusal");
  await page.route("**/api/actions/invite", (route) => route.continue({ url: `${AT}/api/actions/wiring-fill`, postData: JSON.stringify({ service: "nobody", capability: "media.serve", dry_run: true }) }));
  await press(page, "Offer an account"); await page.waitForTimeout(1500);
  await page.getByLabel(/name/i).first().fill("bea"); await press(page, "Preview the offer"); await page.waitForTimeout(8000); await shot(page, "two-ways-out");
  await page.unroute("**/api/actions/invite");
  const ways = page.getByRole("list", { name: "Ways out" }).filter({ hasText: "lemonfiber catalogue" });
  if (await ways.count() === 0) return say("MISSING", "the refusal's ways out");
  const drawn = await ways.first().getByRole("listitem").allInnerTexts(); say("ways out", drawn.join(" | ").replaceAll("\n", " "));
  if (drawn.length !== 2 || !drawn[0].includes("What to do") || !drawn[1].includes("Or") || !drawn[1].includes("lemonfiber wiring")) say("MISSING", "both ways out in their order, each with its command");
});
await phase("member signs in", async () => {
  person = await fresh(); await person.goto(AT); await person.waitForLoadState("networkidle");
  await person.getByLabel("Your name").fill("ann"); await person.getByLabel("Your password").fill(THEIRS); await press(person, "Sign in"); await person.waitForTimeout(8000);
  if (await person.getByLabel("Your password").count() > 0) say("DRIVER", "the member did not get in"); await shot(person, "member");
});
for (const p of ["/", "/held", "/find", ...PLACES.slice(1)]) await phase(`member ${p}`, () => look(person, p, `member${p.replaceAll("/", "-")}`));
await phase("member searches", async () => {
  await look(person, "/find", "find"); await person.getByRole("searchbox").fill("Big Buck Bunny"); await person.keyboard.press("Enter"); await person.waitForTimeout(15000); await shot(person, "found");
});
await phase("member plays", async () => {
  await look(person, "/held", "shelf"); await person.getByText("Drive Fixture").first().click(); await person.waitForTimeout(4000); await shot(person, "title");
  await act(person, "Play").click(); await person.waitForTimeout(25000); await shot(person, "playing");
  const v = await person.evaluate(() => { const one = document.querySelector("video"); return one === null ? null : { t: one.currentTime, ready: one.readyState, error: one.error?.message ?? null }; });
  say("video", JSON.stringify(v)); if (v === null || v.t < 1) say("DRIVER", `nothing played: ${(await person.locator("dialog").innerText().catch(() => "")).slice(0, 300)}`);
  if (v !== null) {
    const picture = person.locator("video"), first = await picture.screenshot(); await person.waitForTimeout(2500);
    if (first.equals(await picture.screenshot())) say("DRIVER", "the picture does not move"); else say("picture", "moves");
  }
  say("sound", JSON.stringify(await person.evaluate(() => { const one = document.querySelector("video"); return one === null ? null : { decodedAudioBytes: one.webkitAudioDecodedByteCount, decodedVideoBytes: one.webkitVideoDecodedByteCount, muted: one.muted, volume: one.volume, from: one.currentSrc.slice(0, 80) }; })));
  if ((await person.evaluate(() => document.querySelector("video")?.webkitAudioDecodedByteCount ?? 0)) < 1) say("DRIVER", "no sound was decoded");
  for (const [of, times] of streamed) say("streamed from", `${of} (${times} times)`);
  if (streamed.size === 0) say("DRIVER", "no stream was asked for at another address than the page's");
  await shot(person, "played"); await person.keyboard.press("Escape");
});
expected.push(/^a refusal a member sees (HTTP|console\.error)/);
await phase("a refusal a member sees", async () => {
  const pass = docker("ps", "--format", "{{.Names}}").split("\n").find((one) => /^lemonfiber-pass-\d+$/.test(one));
  if (pass === undefined) return say("DRIVER", "no pass service runs, so stopping it refuses nothing");
  docker("stop", pass);
  await look(person, "/held", "refused-shelf"); await person.getByText("Drive Fixture").first().click(); await person.waitForTimeout(4000);
  if (await act(person, "Play").count() === 0) { await shot(person, "refused-not-offered"); say("not offered", (await person.locator("body").innerText()).slice(0, 600)); }
  else {
    await act(person, "Play").click(); await person.waitForTimeout(12000); await shot(person, "refused-member");
    const told = (await person.locator("dialog[open]").allInnerTexts()).join(" / ").replaceAll("\n", " "); say("the member reads", told);
    if (told === "") say("MISSING", "the refusal");
    const technical = /proxy|domain|certificate|\bpass\b|docker|container|lemonfiber [a-z]+|PLAY-\d+/i.exec(told); if (technical !== null) say("MISSING", `words without a technical side: "${technical[0]}"`);
    if (await person.locator("dialog[open] code").count() > 0) say("MISSING", "a refusal without a command, which a member cannot type");
  }
  docker("start", pass);
});
await phase("signing out", async () => {
  for (const one of [person, page]) { await one.goto(AT); await one.waitForTimeout(3000); await press(one, "Sign out"); await one.getByText("You signed out.").waitFor({ timeout: 20000 }); await shot(one, "signed-out"); }
});
await phase("a backup restored over settings nobody can read", async () => {
  const env = `${process.env.XDG_CONFIG_HOME}/lemonfiber/.env`, root = () => (JSON.parse(cli("config", "get", "DATA_ROOT", "--json") || "{}").data?.settings ?? [])[0]?.value;
  const before = root(); cli("down"); cli("backup"); const kept = `${process.env.XDG_DATA_HOME}/lemonfiber/backups`;
  const archive = readdirSync(kept).sort().at(-1); say("backup", String(archive));
  chmodSync(env, 0o000); const blind = spawnSync(BIN, ["status"], { encoding: "utf8" }); say("unreadable", `${blind.status} ${blind.stdout}${blind.stderr}`.slice(0, 900));
  if (blind.status === 0 || !`${blind.stdout}${blind.stderr}`.includes("move the file aside")) say("DRIVER", "settings nobody can read were not refused with the way out");
  renameSync(env, `${env}.aside`); say("restored", cli("restore", `${kept}/${archive}`).slice(-1200));
  if (before === undefined || root() !== before) say("DRIVER", `the restored data location is ${JSON.stringify(root())}, not ${JSON.stringify(before)}`);
  say("up again", cli("up").slice(-600));
});
expected.push(/^a refusal an operator meets alone (HTTP|console\.error)/);
await phase("a refusal an operator meets alone", async () => {
  const kept = `${process.env.XDG_DATA_HOME}/lemonfiber/backups`; mkdirSync(kept, { recursive: true }); chmodSync(kept, 0o500);
  const own = await fresh(); await own.goto(AT); await own.waitForLoadState("networkidle");
  await own.getByLabel("Your password").fill(PASSWORD); await press(own, "Sign in"); await own.waitForTimeout(4000);
  await look(own, "/storage", "before-removal");
  await own.getByText("Remove the configuration too", { exact: true }).first().click(); await press(own, "List what goes"); await own.waitForTimeout(10000); await shot(own, "removal-listed");
  await press(own, "Yes, remove it");
  const panel = own.getByRole("status", { name: "Removal requests" }); let said = "";
  for (let i = 0; i < 60; i += 1) { await own.waitForTimeout(5000); said = await panel.innerText(); if (/could not be taken|REFUSED|FINISHED|STOPPED SHORT|ENDED EARLY/i.test(said.split("Leave as is").at(-1))) break; }
  await shot(own, "removal-refused"); say("the operator reads", said.replaceAll("\n", " / ").slice(0, 700));
  const ways = await panel.getByRole("list", { name: "Ways out" }).getByRole("listitem").allInnerTexts(); say("ways out", ways.join(" | ").replaceAll("\n", " "));
  if (ways.length < 2 || !ways.some((one) => one.includes("lemonfiber up"))) say("MISSING", "both ways out of a removal whose backup could not be taken, one with its command");
  chmodSync(kept, 0o700);
});
for (const [when, url] of unpictured) if (!blank.has(url)) { at = when; say("console.error", `404 @ ${url}`); }
watching.kill();
timeline();
await browser.close();
console.log(`${faults} faults`);
process.exit(faults === 0 ? 0 : 1);
