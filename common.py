import json, os, subprocess, sys, time, urllib.request, urllib.error, uuid
KEPT = ["CHOWN", "DAC_OVERRIDE", "FOWNER", "SETGID", "SETUID", "KILL"]
failed = []
def sh(*a, ok=True, inp=None):
    r = subprocess.run(list(a), stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, input=inp)
    if ok and r.returncode: print("  COMMAND FAILED", a[:6], r.stdout[-1500:], flush=True)
    return r.stdout
def note(arm, what, held, detail=""):
    print(f"{'HOLDS ' if held else 'FAILS '} | {arm} | {what} | {str(detail)[:400]}", flush=True)
    if not held: failed.append((arm, what))
    return held
def run(name, image, user, caps, mounts, env, port=None, extra=(), command=()):
    sh("docker", "rm", "-f", name, ok=False)
    a = ["docker", "run", "-d", "--name", name, "--security-opt", "no-new-privileges:true", "--cap-drop", "ALL", "--pids-limit", "1024"]
    for c in caps: a += ["--cap-add", c]
    if user: a += ["--user", user]
    for m in mounts: a += ["-v", m]
    for k, v in env.items(): a += ["-e", f"{k}={v}"]
    if port: a += ["-p", f"127.0.0.1:18080:{port}"]
    return sh(*a, *extra, image, *command)
def processes(arm, name):
    pids = [l.split()[1] for l in sh("docker", "top", name, ok=False).splitlines()[1:] if len(l.split()) > 1]
    for pid in pids:
        try: s = dict(l.split(":", 1) for l in open(f"/proc/{pid}/status").read().splitlines() if ":" in l)
        except OSError: continue
        print(f"PROCESS | {arm} | {s['Name'].strip()} | Uid {s['Uid'].split()} Gid {s['Gid'].split()} CapEff {s['CapEff'].strip()} CapPrm {s['CapPrm'].strip()} CapBnd {s['CapBnd'].strip()} CapAmb {s['CapAmb'].strip()} NoNewPrivs {s['NoNewPrivs'].strip()}", flush=True)
def call(method, path, body=None, token=None, raw=None, kind="application/json", base="http://127.0.0.1:18080"):
    data = raw if raw is not None else (json.dumps(body).encode() if body is not None else None)
    q = urllib.request.Request(base + path, data=data, method=method)
    if data is not None: q.add_header("Content-Type", kind)
    if token: q.add_header("Authorization", "Bearer " + token)
    try:
        with urllib.request.urlopen(q, timeout=60) as r: code, out = r.status, r.read()
    except urllib.error.HTTPError as e: code, out = e.code, e.read()
    except Exception as e: return 0, str(e)
    try: return code, json.loads(out)
    except Exception: return code, out[:300].decode("utf8", "replace") if kind else out
def until(f, seconds=120, every=2):
    end = time.time() + seconds
    while time.time() < end:
        v = f()
        if v: return v
        time.sleep(every)
    return None
def owners(path):
    return sorted(set(sh("sudo", "find", path, "-printf", "%U:%G %m %y\n").split("\n")) - {""})
def fresh(at, uid):
    sh("sudo", "rm", "-rf", at)
    for d in ("config", "metadata", "data/audiobooks"): os.makedirs(f"{at}/{d}")
    sh("sudo", "chown", "-R", f"{uid}:{uid}", at)
def ended():
    print("== not holding:", failed)
