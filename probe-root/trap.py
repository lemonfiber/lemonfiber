"""An operator of uid 1000 whose stack somebody runs once with sudo, and what is theirs after."""
import json, os, pathlib, re, subprocess, sys
ROOT = pathlib.Path("/work"); FAILED = []
DIRS = ["--config-dir", str(ROOT / "config"), "--data-dir", str(ROOT / "data")]
BIN = "/usr/local/bin/lemonfiber"
def held(name, true, seen=""):
    print(("PASS " if true else "FAIL ") + name + (f": {str(seen)[:1500]}" if seen != "" else ""), flush=True)
    if not true: FAILED.append(name)
def ran(*args, sudo=False):
    argv = (["sudo"] if sudo else []) + [BIN, *DIRS, *args]
    out = subprocess.run(argv, input="", capture_output=True, text=True)
    print(f"$ {'sudo ' if sudo else ''}lemonfiber {' '.join(args)} -> {out.returncode}", flush=True)
    return out.returncode, out.stdout + out.stderr
def roots():
    own = [ROOT / "config", ROOT / "data"]; apart = ("/stack/config/", "/stack/mounts/")
    listed = subprocess.run(["sudo", "find", *map(str, own), "-uid", "0"], capture_output=True, text=True).stdout.splitlines()
    return [one for one in listed if not any(a in one + "/" for a in apart)]
held("nothing is root's to begin with", not roots(), roots())
for args in (("config", "set", "TZ", "Europe/Oslo"), ("settings", "set", "lan-host=192.0.2.9"), ("up", "library"), ("seed",), ("doctor",), ("backup",)):
    code, said = ran(*args, sudo=True)
    offer = re.search(r"--offer[ =`]*([0-9a-f-]+)", said)
    if offer: code, said = ran(*args, "--offer", offer.group(1), sudo=True)
    held(f"after sudo {args[0]}: nothing of lemonfiber's own is root's", not roots(), roots())
secret = [p for p in (ROOT / "config").rglob("*") if p.is_file()]
held("every file of the settings is its owner's alone or was not a secret", all(p.stat().st_uid == 1000 for p in secret), len(secret))
code, said = ran("config", "get", "TZ"); held("the operator reads what root set", code == 0 and "Oslo" in said, said[:300])
code, said = ran("config", "set", "TZ", "Europe/Rome"); held("the operator changes it", code == 0, said[-600:])
code, said = ran("up", "library"); held("the operator starts the stack", code == 0, said[-900:])
code, said = ran("doctor"); held("the doctor names nothing of root's", "These belong to root" not in said)
env = ROOT / "config/lemonfiber/.env"; subprocess.run(["sudo", "chown", "0:0", str(env)])
code, said = ran("config", "get", "TZ"); held("settings of root's are refused by name, and no command gives them away", code != 0 and str(env) in said and "user 1000 and group 1000" in said and "chown" not in said, said[-900:])
code, said = ran("config", "set", "TZ", "Europe/Paris", sudo=True); held("nor does root read or give away what it did not make in this run", code != 0 and env.stat().st_uid == 0, said[-900:])
subprocess.run(["sudo", "chown", "1000:1000", str(env)])
code, said = ran("config", "set", "PUID", "0"); held("root as the services' user is refused with what to give", code != 0 and "1000:1000" in said, said[:600])
text = env.read_text(); env.write_text(text + "PUID=0\n"); code, said = ran("doctor")
held("the doctor names a 0 put there by hand", "which is root: PUID" in said); env.write_text(text)
kept = ROOT / "config/lemonfiber/baseline.json"; subprocess.run(["sudo", "chown", "0:0", str(kept)])
code, said = ran("doctor"); found = re.search(r"sudo chown -h 1000:1000 \S+baseline.json\S*", said)
held("the doctor itself names what else is root's", bool(found), "\n".join(l for l in said.splitlines() if "root" in l)[:1200])
subprocess.run(["sudo", "chown", "1000:1000", str(kept)])
stack = next(p for p in (ROOT / "data").rglob("stack") if p.is_dir())
def whose(at):
    out = subprocess.run(["sudo", "find", str(at), "-printf", "%U:%G %p\n"], capture_output=True, text=True).stdout
    return sorted(out.splitlines())
other = stack / "config" / "somebody"; subprocess.run(["sudo", "mkdir", "-p", str(other / "deep")])
subprocess.run(["sudo", "chown", "-R", "1005:1005", str(other)])
before = whose(stack / "config"); held("the services' files are of more than one user", any(l.startswith("1005:") for l in before), len(before))
subprocess.run(["sudo", "chown", "0:0", str(stack)]); subprocess.run(["sudo", "mkdir", str(stack / "made")]); subprocess.run(["sudo", "touch", str(stack / "made" / "one")])
typed = []
for _ in range(4):
    code, said = ran("doctor"); shown = re.findall(r"sudo chown -hR? 1000:1000 [^\n`]+", said)
    if not shown: break
    typed += shown
    for one in shown: subprocess.run(one, shell=True)
print("typed:", typed)
held("the doctor gives a command for a stack directory of root's", bool(typed), said[-600:])
held("no command goes through the stack directory", all("-hR" not in one or str(stack) not in one.replace("'", "").split() for line in typed for one in line.split(" && ")), typed)
held("typed as shown, nothing of lemonfiber's own is root's", not roots(), roots())
held("and every file of the services is still whose it was", whose(stack / "config") == before)
target = pathlib.Path("/etc/roots-own"); subprocess.run("echo of-root | sudo tee /etc/roots-own", shell=True, capture_output=True)
held_there = lambda: subprocess.run(["sudo", "cat", str(target)], capture_output=True, text=True).stdout
files = sorted(p for p in stack.rglob("*") if not str(p).startswith((str(stack / "config") + "/", str(stack / "mounts") + "/")) and p.is_file() and p.stat().st_uid == 1000)
print("files of the stack:", len(files), files[:6])
for one in files:
    one.rename(str(one) + ".away"); one.symlink_to(target)
for args in (("up", "library"), ("config", "set", "TZ", "Europe/Oslo")):
    code, said = ran(*args, sudo=True); print(said[-900:])
    held(f"sudo {args[0]} writes through no link of the operator's", held_there() == "of-root\n", held_there()[:200])
for one in files:
    one.unlink(missing_ok=True); os.rename(str(one) + ".away", one)
print("FAILED: " + "; ".join(FAILED) if FAILED else "EVERY CHECK PASSED"); sys.exit(bool(FAILED))
