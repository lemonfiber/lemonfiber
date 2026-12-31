#!/bin/bash
# Each time what is seen of the media server and its adapter changes: the container, its state,
# its networks, its ports, whether the key beside it is there, and the ports the closed project gives.
stack=/tmp/lemonfiber-arm-upgrade/data/lemonfiber/stack
last=
while sleep 2; do
  now=$(
    for one in $(docker ps -aq --filter name=jellyfin); do
      docker inspect --format '{{.Name}} {{printf "%.12s" .Id}} {{.State.Status}} {{.HostConfig.NetworkMode}} bound={{json .HostConfig.PortBindings}} ports={{json .NetworkSettings.Ports}} networks={{range $name, $_ := .NetworkSettings.Networks}}{{$name}},{{end}}' "$one" 2>&1
    done
    sudo find "$stack/config/jellyfin-adapter" -name '*.key' -printf '%f %u:%g %m %s %TT\n' 2>/dev/null
    for closed in "$stack"/*.lemonfiber-closed.yml "$stack"/.lemonfiber-closed.yml; do
      [ -f "$closed" ] && python3 - "$closed" <<'PY'
import sys, yaml
held = yaml.safe_load(open(sys.argv[1]))
nets = held.get("networks") or {}
for name, one in (held.get("services") or {}).items():
    if "jellyfin" in name:
        joined = list(one.get("networks") or [])
        print("closed", name, one.get("ports"), one.get("network_mode"),
              [(n, (nets.get(n) or {}).get("internal")) for n in joined])
PY
    done
  )
  if [ "$now" != "$last" ]; then
    printf '== %s\n%s\n' "$(date +%s)" "$now"
    last=$now
  fi
done
