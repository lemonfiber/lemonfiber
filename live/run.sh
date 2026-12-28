#!/bin/bash
# run.sh <lemonfiber binary> [setup|all]
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"; bin="$1"; until="${2:-all}"
[ -e "$bin" ] || { echo "missing $bin"; exit 2; }
free=$(df -g / | awk 'END{print $4}'); [ "$free" -ge 16 ] || { echo "only $free GiB free"; exit 2; }
gone() {
  for _ in 1 2 3 4 5; do
    docker rm -fv gf-live-engine >/dev/null 2>&1; docker volume rm gf-live-work >/dev/null 2>&1
    [ -z "$(docker ps -aq --filter name=^gf-live-engine$)$(docker volume ls -q --filter name=^gf-live-work$)" ] && return 0
    sleep 5
  done
  echo "NOT REMOVED: gf-live-engine or gf-live-work"
}
watched() { while sleep 20; do [ "$(df -g / | awk 'END{print $4}')" -ge 13 ] || { echo "below 13 GiB free, stopping"; docker kill gf-live-engine >/dev/null; return; }; done; }
trap 'kill "$watcher" 2>/dev/null; gone' EXIT; watcher=""; gone
watched & watcher=$!
docker build -q --platform linux/amd64 -t gf-live-runner "$here" >/dev/null
docker volume create gf-live-work >/dev/null
numbers=(-e NUMBERS=none); [ -e "$here/numbers.py" ] && numbers=(-v "$here/numbers.py":/given/numbers.py:ro)
docker run -d --privileged --name gf-live-engine -v gf-live-work:/work \
  -v "$bin":/given/lemonfiber:ro \
  -v "$here/proof.py":/given/proof.py:ro -v "$here/shots.py":/given/shots.py:ro \
  "${numbers[@]}" \
  -e DOCKER_TLS_CERTDIR= docker:29-dind --host=unix:///var/run/docker.sock >/dev/null
for _ in $(seq 60); do docker exec gf-live-engine docker info >/dev/null 2>&1 && break; sleep 1; done
docker exec gf-live-engine docker info --format 'throwaway engine {{.ServerVersion}} {{.Architecture}}'
docker save gf-live-runner | docker exec -i gf-live-engine docker load
docker exec gf-live-engine chown 1000:1000 /work
group="$(docker exec gf-live-engine stat -c %g /var/run/docker.sock)"
docker exec gf-live-engine docker run --rm --name gf-live-run --platform linux/amd64 --network host \
  --user 1000:1000 --group-add "$group" -e HOME=/work/home \
  -v /var/run/docker.sock:/var/run/docker.sock -v /work:/work -v /given:/plugins:ro \
  -v /given/lemonfiber:/usr/local/bin/lemonfiber:ro \
  gf-live-runner timeout "${PROOF_LIMIT:-5400}" python3 -I -u /plugins/proof.py "$until" && code=0 || code=$?
mkdir -p "$here/pictures"; docker cp gf-live-engine:/work/shots/. "$here/pictures/" 2>/dev/null || true; rm -f "$here/pictures/signing" "$here/pictures/shots.py"
exit "$code"
