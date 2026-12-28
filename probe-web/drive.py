import os, pty, re, select, subprocess, sys, threading, time, pathlib, secrets, json
BIN=os.environ["BIN"]; OUT=pathlib.Path(os.environ["OUT"]); OUT.mkdir(parents=True,exist_ok=True)
HOME=pathlib.Path(os.environ["RUNNER_TEMP"])/"home"; HOME.mkdir(exist_ok=True)
DATA=pathlib.Path(os.environ["RUNNER_TEMP"])/"data"; DATA.mkdir(exist_ok=True)
env={**os.environ,"HOME":str(HOME),"XDG_CONFIG_HOME":str(HOME/".config"),"XDG_DATA_HOME":str(HOME/".local/share"),"DOCKER_CONFIG":os.path.expanduser("~/.docker")}
PORT="8765"; password=secrets.token_urlsafe(18)
pid,fd=pty.fork()
if pid==0:
    os.execve(BIN,[BIN,"ui","--port",PORT,"--no-browser","--set-password"],env)
said=b""
def pump():
    global said
    while True:
        try: b=os.read(fd,65536)
        except OSError: return
        if not b: return
        said+=b
threading.Thread(target=pump,daemon=True).start()
def text(): return re.sub(r"\x1b\[[0-9;?]*[a-zA-Z]","",said.decode(errors="replace"))
answered=-1
for _ in range(120):
    time.sleep(1)
    now=text()
    if "http://127.0.0.1:"+PORT in now or "http://localhost:"+PORT in now: break
    if now and not now.endswith("\n") and len(now)!=answered:
        os.write(fd,(password+"\n").encode()); time.sleep(1); answered=len(text())
out=text()
token=None
m=re.search(r"ask you for:\s+([A-Za-z0-9_\-]{16,})",out)
if m: token=m.group(1)
masked=out.replace(password,"<password>")
if token: masked=masked.replace(token,"<token>")
print("UI SAID\n"+masked,flush=True)
if not token: sys.exit("no token read")
print("::add-mask::"+token); print("::add-mask::"+password)
r=subprocess.run(["node","drive.mjs"],cwd=os.environ["RUNNER_TEMP"]+"/pw",env={**env,"AT":f"http://127.0.0.1:{PORT}","TOKEN":token,"PASSWORD":password,"DATA":str(DATA),"PLAYWRIGHT_BROWSERS_PATH":os.path.expanduser("~/.cache/ms-playwright")})
tail=text()[len(out):].replace(password,"<password>").replace(token,"<token>")
print("UI SAID SINCE\n"+tail[-4000:],flush=True)
os.kill(pid,15)
sys.exit(r.returncode)
