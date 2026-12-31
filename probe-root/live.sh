#!/bin/bash
# live.sh <root|user|kept|healed|changed|remapped|variant|rootless>...: each case over a machine cleaned of the one before
set -uo pipefail
here="$(cd "$(dirname "$0")" && pwd)"; verdicts=(); bad=0
sudo install -m 755 "$BIN/lemonfiber" /usr/local/bin/lemonfiber
sudo install -m 755 "$BIN/lemonfiber-before" /usr/local/bin/lemonfiber-before
id -un 1000 >/dev/null 2>&1 || sudo useradd -u 1000 -m one-thousand
sudo usermod -aG docker "$(id -un 1000)"
sudo install -d -m 755 /usr/local/lib/proof; sudo install -m 644 "$here"/*.py /usr/local/lib/proof/; sudo cp -R "$here/mypage" /usr/local/lib/proof/; here=/usr/local/lib/proof
as() { if [ "$uid" = 0 ]; then sudo env HOME=/work/home "$@"; else sudo -u "$(id -un 1000)" env HOME=/work/home "$@"; fi; }
cleaned() {
  docker ps -aq | xargs -r docker rm -fv >/dev/null 2>&1
  docker network ls --format '{{.Name}}' | grep lemonfiber | xargs -r docker network rm >/dev/null 2>&1
  sudo rm -rf /work /srv/kept; sudo mkdir -p /work /srv/kept
}
told() {
  echo "--- who owns what"
  sudo find /work/data/lemonfiber/stack/config /work/data/lemonfiber/stack/mounts /work/media -maxdepth 3 -printf '%U:%G %m %p\n' 2>/dev/null | grep -v -E '/(www|cache|Backups|logs|metadata)/' | head -150
  echo "--- what is still root's in a directory a service mounts"
  sudo find /work/data/lemonfiber/stack/config /work/data/lemonfiber/stack/mounts -mindepth 2 -uid 0 -printf '%U:%G %m %p\n' 2>/dev/null | head -60
  echo "--- who runs as what"
  for c in $(docker ps -aq); do docker inspect -f '{{.Name}} user={{.Config.User}} {{.State.Status}} restarts={{.RestartCount}}' "$c"; done | sort
  echo "--- what was denied"
  for c in $(docker ps -a --format '{{.Names}}'); do docker logs "$c" 2>&1 | grep -i -E 'denied|not permitted|EACCES' | head -3 | sed "s/^/$c: /"; done
}
for which in "$@"; do
  echo "================ $which"; cleaned; uid=0
  LOCATION=media
  if [ "$which" = user ] || [ "$which" = trap ]; then uid=1000; sudo chown 1000:1000 /work; fi
  if [ "$which" = trap ]; then echo "$(id -un 1000) ALL=(ALL) NOPASSWD: ALL" | sudo tee /etc/sudoers.d/one-thousand >/dev/null; fi
  if [ "$which" = kept ]; then LOCATION=was-there; sudo mkdir /work/was-there; fi
  if [ "$which" = remapped ] || [ "$which" = variant ]; then
    echo '{"userns-remap":"default"}' | sudo tee /etc/docker/daemon.json; sudo systemctl restart docker; sleep 5
    docker info --format '{{.SecurityOptions}}'
  fi
  if [ "$which" = rootless ]; then
    engine="$(docker version --format '{{.Server.Version}}')"; echo "engine $engine"
    sudo systemctl stop docker docker.socket; echo '{}' | sudo tee /etc/docker/daemon.json >/dev/null
    sudo apt-get install -y -qq uidmap slirp4netns >/dev/null
    curl -fsSL "https://download.docker.com/linux/static/stable/x86_64/docker-rootless-extras-$engine.tgz" | sudo tar -xz --strip-components=1 -C /usr/local/bin
    command -v dockerd-rootless.sh dockerd rootlesskit slirp4netns newuidmap || { verdicts+=("NOT RUN rootless: no engine"); bad=1; continue; }
    sudo sysctl -w kernel.apparmor_restrict_unprivileged_userns=0; grep "$(id -un)" /etc/subuid || echo "$(id -un):300000:65536" | sudo tee -a /etc/subuid /etc/subgid
    export XDG_RUNTIME_DIR="/run/user/$(id -u)"; sudo mkdir -p "$XDG_RUNTIME_DIR"; sudo chown "$(id -u)" "$XDG_RUNTIME_DIR"
    (dockerd-rootless.sh --host "unix://$XDG_RUNTIME_DIR/docker.sock" > /tmp/rootless.log 2>&1 &); export DOCKER_HOST="unix://$XDG_RUNTIME_DIR/docker.sock"
    for _ in $(seq 60); do docker info >/dev/null 2>&1 && break; sleep 1; done
    docker info --format '{{.SecurityOptions}}' | grep rootless || { tail -40 /tmp/rootless.log; verdicts+=("NOT RUN rootless: the engine did not start"); bad=1; continue; }
    sudo chown "$(id -u):$(id -g)" /work; echo "the operator is $(id -u):$(id -g)"
    ok=1; mkdir -p /work/home
    for asked in "setup --yes --protocols usenet --data-location /work/media --library docker --vpn false --household false --autostart false" "up library" "doctor"; do
      said="$(env HOME=/work/home lemonfiber --config-dir /work/config --data-dir /work/data $asked 2>&1 </dev/null)"; echo "\$ lemonfiber ${asked%% --*} -> $?"; echo "$said" | grep -n -i -B2 -A8 'rootless\|runs as root' | cut -c1-500; echo "last:"; echo "$said" | tail -8 | cut -c1-500
      echo "$said" | grep -q "rootless Docker engine" || ok=0
    done
    [ -z "$(docker ps -aq)" ] || ok=0
    echo "what stands in the directories of a refused setup:"; find /work -maxdepth 4 | head -20; docker images -q | wc -l
    [ $ok = 1 ] && verdicts+=("PASS rootless") || { verdicts+=("FAIL rootless"); bad=1; }
    told; pkill -f dockerd-rootless; pkill rootlesskit; unset DOCKER_HOST; sudo systemctl start docker; sleep 5
    plain="$(sudo -u "$(id -un 1000)" env HOME=/tmp lemonfiber --config-dir /tmp/none --data-dir /tmp/none-data doctor 2>&1 </dev/null | grep 'An engine that runs as root')"; echo "an ordinary engine: $plain"
    case "$plain" in *✓*) verdicts+=("PASS ordinary");; *) verdicts+=("FAIL ordinary"); bad=1;; esac; continue
  fi
  if [ "$which" = healed ]; then
    echo "--- set up and started by root with the build before the cure"
    as env LEMONFIBER=lemonfiber-before python3 -I -u "$here/proof.py" start; echo "the build before ended with $?"; told
  fi
  depth=start; case "$which" in root) depth=all;; user) depth=after;; kept) depth=kept;; remapped) depth=refused;; esac; tested=lemonfiber; [ "$which" = variant ] && tested=lemonfiber-variant
  if as env LOCATION="$LOCATION" LEMONFIBER="$tested" python3 -I -u "$here/proof.py" "$depth" && { [ "$which" != trap ] || { as python3 -I -u "$here/trap.py"; one=$?; as python3 -I -u "$here/attack.py" && [ $one = 0 ]; }; }; then verdicts+=("PASS $which"); else verdicts+=("FAIL $which"); bad=1; fi
  told
done
echo "================ verdicts"; printf '%s\n' "${verdicts[@]}"; exit $bad
