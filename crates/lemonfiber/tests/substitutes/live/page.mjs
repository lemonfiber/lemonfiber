/**
 * Loads one page in a headless browser and prints, as one line of JSON, what it asked another
 * host for, which pictures it drew and which of the page's own status checks came back up.
 *
 * Usage: node page.mjs <browser program> <url>
 *
 * Every request to another host is recorded and refused, so none leaves the machine. The
 * browser is spoken to over its own pipes, so nothing beside it and Node is needed.
 */
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const PATIENCE_MS = 90_000;
const SETTLED_MS = 4_000;
const ASKED_EVERY_MS = 500;
const REFUSED_FROM = 400;
const FORBIDDEN = 403;
/** Where each dashboard's page asks its own server whether a service is up, and what says it is. */
const CHECKS = {
  '/api/siteMonitor': ({ status }) => status >= 200 && status <= FORBIDDEN,
  '/status-check/': ({ successStatus }) => successStatus === true,
};

const [program, url] = process.argv.slice(2);
const own = new URL(url).host;
const profile = mkdtempSync(join(tmpdir(), 'lemonfiber-page-'));
const browser = spawn(
  program,
  [
    '--headless=new',
    '--remote-debugging-pipe',
    '--no-first-run',
    '--disable-background-networking',
    '--window-size=1600,8000',
    `--user-data-dir=${profile}`,
    'about:blank',
  ],
  { stdio: ['ignore', 'ignore', 'ignore', 'pipe', 'pipe'] },
);
const [, , , told, said] = browser.stdio;

/** Ends the run with `code`, the browser stopped and its profile taken away. */
function done(code) {
  browser.once('exit', () => {
    rmSync(profile, { recursive: true, force: true, maxRetries: 5 });
    process.exit(code);
  });
  browser.kill('SIGKILL');
}

browser.once('error', (why) => {
  console.error(`${program}: ${why.message}`);
  rmSync(profile, { recursive: true, force: true });
  process.exit(1);
});
setTimeout(() => {
  console.error(`${url} did not settle within ${PATIENCE_MS} ms: ${saw()}`);
  done(1);
}, PATIENCE_MS).unref();

const refused = new Set();
let shown = 'no picture yet';

/** What the page came to so far: its pictures, each request its own host refused, and its checks. */
function saw() {
  const turned = [...refused].join(', ') || 'nothing';
  return `it showed ${shown}, its host refused ${turned}, its checks: ${JSON.stringify([...checks])}`;
}

/** Every status check the page asked, by its address: whether it came back up, or nothing yet. */
const checks = new Map();

/** What a check at `address` answers where it says a service is up, where it is one. */
function upAt(address) {
  const { host, pathname } = new URL(address);
  return host === own ? CHECKS[pathname] : undefined;
}

const waiting = new Map();
const heard = new Map();
let asked = 0;

/** Asks the browser for `method`, in `session` where one is given. */
function ask(method, params = {}, session = undefined) {
  asked += 1;
  const id = asked;
  told.write(`${JSON.stringify({ id, method, params, sessionId: session })}\0`);
  return new Promise((answered, failed) => waiting.set(id, { answered, failed, method }));
}

let held = '';
said.setEncoding('utf8');
said.on('data', (text) => {
  const messages = (held + text).split('\0');
  held = messages.pop();
  for (const message of messages.map((one) => JSON.parse(one))) {
    if (message.id === undefined) {
      heard.get(message.method)?.(message.params);
      continue;
    }
    const { answered, failed, method } = waiting.get(message.id);
    waiting.delete(message.id);
    if (message.error) {
      failed(new Error(`${method}: ${message.error.message}`));
    } else {
      answered(message.result);
    }
  }
});

/** Whether `address` is carried by the page itself or asked of the page's own host. */
function isOwn(address) {
  const { protocol, host } = new URL(address);
  return protocol === 'data:' || protocol === 'blob:' || host === own;
}

const DRAWN = `[...document.images].map((one) => ({
  at: one.currentSrc || one.src,
  drawn: one.complete && one.naturalWidth > 0,
}))`;

try {
  const outside = new Set();
  const { targetId } = await ask('Target.createTarget', { url: 'about:blank' });
  const { sessionId } = await ask('Target.attachToTarget', { targetId, flatten: true });
  heard.set('Fetch.requestPaused', ({ requestId, request }) => {
    const leaves = !isOwn(request.url);
    if (leaves) {
      outside.add(request.url);
    }
    const next = leaves
      ? ask('Fetch.failRequest', { requestId, errorReason: 'BlockedByClient' }, sessionId)
      : ask('Fetch.continueRequest', { requestId }, sessionId);
    next.catch(() => undefined);
  });
  let turnedAway;
  heard.set('Network.responseReceived', ({ type, response }) => {
    if (response.status < REFUSED_FROM || !isOwn(response.url)) {
      return;
    }
    refused.add(`${response.url} (${response.status})`);
    if (type === 'Document') {
      turnedAway = response.status;
    }
  });
  const asking = new Map();
  heard.set('Network.requestWillBeSent', ({ requestId, request }) => {
    if (upAt(request.url)) {
      asking.set(requestId, request.url);
      checks.set(request.url, checks.get(request.url));
    }
  });
  heard.set('Network.loadingFinished', ({ requestId }) => {
    const address = asking.get(requestId);
    if (!address) {
      return;
    }
    asking.delete(requestId);
    ask('Network.getResponseBody', { requestId }, sessionId)
      .then(({ body }) => checks.set(address, upAt(address)(JSON.parse(body))))
      .catch(() => checks.set(address, false));
  });
  heard.set('Network.loadingFailed', ({ requestId }) => {
    if (asking.has(requestId)) {
      checks.set(asking.get(requestId), false);
      asking.delete(requestId);
    }
  });
  await ask('Network.enable', {}, sessionId);
  await ask('Network.setBypassServiceWorker', { bypass: true }, sessionId);
  await ask('Fetch.enable', { patterns: [{ urlPattern: '*' }] }, sessionId);
  await ask('Page.enable', {}, sessionId);
  const { errorText } = await ask('Page.navigate', { url }, sessionId);
  if (errorText) {
    throw new Error(`${url}: ${errorText}`);
  }

  let since = Date.now();
  let pictures = [];
  while (pictures.length === 0 || Date.now() - since < SETTLED_MS) {
    await new Promise((resolve) => setTimeout(resolve, ASKED_EVERY_MS));
    if (turnedAway) {
      throw new Error(`${url} answered ${turnedAway}`);
    }
    const { result } = await ask(
      'Runtime.evaluate',
      { expression: DRAWN, returnByValue: true },
      sessionId,
    );
    pictures = result.value ?? [];
    const now = JSON.stringify({ pictures, outside: [...outside] });
    if (now !== shown) {
      shown = now;
      since = Date.now();
    }
  }
  while ([...checks.values()].includes(undefined)) {
    await new Promise((resolve) => setTimeout(resolve, ASKED_EVERY_MS));
  }
  const checked = (up) =>
    [...checks].filter(([, came]) => came === up).map(([address]) =>
      decodeURIComponent(address.replaceAll('+', ' ')),
    );
  const at = (drawn) => [
    ...new Set(pictures.filter((one) => one.drawn === drawn).map((one) => one.at)),
  ];
  console.log(
    JSON.stringify({
      outside: [...outside],
      drawn: at(true),
      undrawn: at(false),
      up: checked(true),
      down: checked(false),
    }),
  );
  done(0);
} catch (why) {
  console.error(why.message);
  done(1);
}
