import { appendFileSync } from "node:fs";
import { spawn } from "node:child_process";
const { OUT, LAN = "172.17.0.1" } = process.env;
const now = () => new Date().toISOString();
spawn("docker", ["events", "--filter", "type=container", "--format", "{{.TimeNano}} {{.Action}} {{.Actor.Attributes.name}} {{.Actor.Attributes.exitCode}}"], { stdio: ["ignore", "pipe", "ignore"] })
  .stdout.on("data", (d) => { for (const l of String(d).split("\n")) if (/lemonfiber-(door|jellyfin)/.test(l) && !/exec_/.test(l)) appendFileSync(`${OUT}/events.txt`, `${now()} ${l.split(" ").slice(1).join(" ")}\n`); });
for (;;) {
  const from = Date.now();
  const said = await fetch(`http://${LAN}:8096/System/Info/Public`, { signal: AbortSignal.timeout(20000) }).then(async (r) => { await r.arrayBuffer(); return String(r.status); }, (e) => String(e.cause?.code ?? e.name));
  appendFileSync(`${OUT}/door.txt`, `${now()} ${said} ${Date.now() - from}ms\n`);
  await new Promise((r) => setTimeout(r, 2000));
}
