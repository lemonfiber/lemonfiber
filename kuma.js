const { io } = require("socket.io-client");
const [,, what] = process.argv; const s = io("http://127.0.0.1:3001", { transports: ["websocket"] });
const ask = (n, ...a) => new Promise((r) => { const t = setTimeout(() => r({ ok: false, msg: "no answer" }), 30000); s.emit(n, ...a, (x) => { clearTimeout(t); r(x); }); });
const beats = {}; s.on("heartbeat", (b) => { (beats[b.monitorID] ||= []).push([b.status, b.msg]); });
let list = {}; s.on("monitorList", (l) => { list = l; });
const say = (k, v) => console.log(JSON.stringify([k, v]));
s.on("connect_error", (e) => say("connect_error", e.message));
s.on("connect", async () => {
  await new Promise((r) => setTimeout(r, 4000));
  const who = { username: "keeper", password: "A-long-test-pass-1", token: "" };
  if (what === "first") { say("needSetup", await new Promise((r) => s.emit("needSetup", r))); say("setup", await ask("setup", who.username, who.password)); }
  say("login", (await ask("login", who)).ok);
  if (what === "first") {
    const base = { interval: 20, retryInterval: 20, resendInterval: 0, maxretries: 0, timeout: 15, active: true, notificationIDList: {}, accepted_statuscodes: ["200-299"], method: "GET", maxredirects: 10, conditions: [], kafkaProducerBrokers: [], kafkaProducerSaslOptions: { mechanism: "None" }, rabbitmqNodes: [], packetSize: 56, dns_resolve_type: "A", dns_resolve_server: "1.1.1.1" };
    const ids = {};
    for (const m of [{ type: "http", name: "http", url: "http://127.0.0.1:3001/api/entry-page" }, { type: "ping", name: "ping", hostname: "127.0.0.1" }, { type: "port", name: "port", hostname: "127.0.0.1", port: 3001 }, { type: "real-browser", name: "real-browser", url: "http://127.0.0.1:3001/", timeout: 40 }]) { const r = await ask("add", { ...base, ...m }); say("add " + m.name, r.ok ? true : r.msg); ids[r.monitorID] = m.name; }
    await new Promise((r) => setTimeout(r, 50000));
    for (const [id, name] of Object.entries(ids)) say("beat " + name, (beats[id] || []).slice(-1)[0] || null);
    say("addStatusPage", (await ask("addStatusPage", "House", "house")).ok);
    const png = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
    const r = await ask("saveStatusPage", "house", { slug: "house", title: "House", description: "", theme: "auto", published: true, showTags: false, domainNameList: [], customCSS: "", footerText: "", showPoweredBy: true, autoRefreshInterval: 300, analyticsType: null, analyticsId: "", analyticsScriptUrl: "", rssTitle: "" }, png, []); say("saveStatusPage", r.ok ? true : r.msg);
  } else { await new Promise((r) => setTimeout(r, 3000)); say("monitors", Object.keys(list).length); }
  process.exit(0);
});
setTimeout(() => { say("connect", "never"); process.exit(1); }, 200000);
