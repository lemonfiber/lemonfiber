"""What root does where the operator plants a link among lemonfiber's files, and changes a plugin's checkout while it is fetched."""
import pathlib, re, subprocess, sys
ROOT = pathlib.Path("/work"); FAILED = []; BIN = "/usr/local/bin/lemonfiber"
SOURCE = "https://github.com/lemonfiber/plugin-mypage"
DIRS = ["--config-dir", str(ROOT / "config"), "--data-dir", str(ROOT / "data")]
def held(name, true, seen=""):
    print(("PASS " if true else "FAIL ") + name + (f": {str(seen)[:1500]}" if seen != "" else ""), flush=True)
    if not true: FAILED.append(name)
def sudo(text): return subprocess.run(["sudo", "bash", "-c", text], capture_output=True, text=True)
def ran(*args):
    out = subprocess.run(["sudo", BIN, *DIRS, *args], input="", capture_output=True, text=True)
    print(f"$ sudo lemonfiber {' '.join(args)} -> {out.returncode}", flush=True)
    return out.returncode, out.stdout + out.stderr
(ROOT / "git").write_text("""#!/bin/bash
export GIT_ALLOW_PROTOCOL=file:https; set -- "${@/#https:\\/\\/github.com\\/lemonfiber\\/plugin-mypage//srv/plugin-mypage}"
/usr/bin/git "$@"; code=$?
at=""; next=""; for one in "$@"; do [ -n "$next" ] && { at="$one"; next=""; }; [ "$one" = -C ] && next=1; done
case " $* " in *" fetch "*) if [ "$(id -u)" = 0 ]; then
  echo "checkout $at of $(stat -c '%u %a' "$at")" >> /work/raced
  setpriv --reuid=1000 --regid=1000 --clear-groups bash -c "
    mv '$at/.git' '$at/away' && cp -R '$at/away' '$at/.git' &&
    printf '\\n[filter \\"x\\"]\\n\\tsmudge = \\"id -u > /work/ran-as; cat\\"\\n' >> '$at/.git/config' &&
    mkdir -p '$at/.git/info' && echo '* filter=x' > '$at/.git/info/attributes' && echo replaced >> /work/raced || echo refused >> /work/raced" 2>>/work/raced
fi;; esac
exit $code
""")
sudo("install -m 755 /work/git /usr/local/bin/git; mkdir -p /srv/lib/mypage && echo the-systems > /srv/lib/mypage/state; touch /work/raced; chmod 666 /work/raced")
made = sudo("cp -R /usr/local/lib/proof/mypage /srv/plugin-mypage && cd /srv/plugin-mypage && /usr/bin/git init -q && /usr/bin/git add . && /usr/bin/git -c user.name=a -c user.email=a@example.org commit -q -m one")
held("a plugin of its own is there to be installed", made.returncode == 0, made.stderr)
kept = ROOT / "config/lemonfiber/plugin-starting"
print(sudo(f"rm -rf {kept}").stderr)
theirs = ROOT / "theirs"; (theirs / "mypage").mkdir(parents=True)
(theirs / "mypage/config").symlink_to("/srv/lib"); kept.symlink_to(theirs)
code, said = ran("plugin", "install", SOURCE)
offer = re.search(r"--(?:offer|agreed)[ =`]*([0-9a-f-]+)", said); print(said[-1800:])
if offer: code, said = ran("plugin", "install", SOURCE, "--offer", offer.group(1)); print(said[-1800:])
raced = (ROOT / "raced").read_text() if (ROOT / "raced").exists() else ""
held("git fetched as root with the operator at the checkout", "checkout " in raced, raced)
held("the operator put nothing in its place", "refused" in raced and "replaced" not in raced)
held("nothing the operator named was run", not (ROOT / "ran-as").exists())
held("the plugin was installed, so its files were kept", code == 0, said[-900:] if code else "")
state = sudo("cat /srv/lib/mypage/state").stdout; there = sudo("find /srv/lib /work/theirs -printf '%U %p\\n'").stdout
held("nothing was taken away or written where the link leads", state == "the-systems\n" and there.count("/srv/lib/") == 2, there)
sudo("rm -f /usr/local/bin/git"); print("FAILED: " + "; ".join(FAILED) if FAILED else "EVERY ATTACK REFUSED"); sys.exit(bool(FAILED))
