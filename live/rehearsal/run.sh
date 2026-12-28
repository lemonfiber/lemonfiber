#!/bin/bash
# The proof's own steps on the real Grafana and its real adapter, with lemonfiber and its listener made up.
# rehearsal/run.sh <Grafana image> <adapter image> <directory holding the plugin's source>
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"; umask 077
export REHEARSAL="$RUNNER_TEMP/rehearsal"; mkdir -p "$REHEARSAL/adapter"
for one in key adapter.key password; do openssl rand -hex 32 | tr -d '\n' > "$REHEARSAL/$one"; done
cp "$REHEARSAL/adapter.key" "$REHEARSAL/adapter/lemonfiber.key"
printf '{"password":"%s"}' "$(cat "$REHEARSAL/password")" > "$REHEARSAL/adapter/upstream.json"
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 2 -subj /CN=host.docker.internal \
  -addext subjectAltName=DNS:host.docker.internal -keyout "$REHEARSAL/cert.key" -out "$REHEARSAL/cert.pem" 2>/dev/null
mkdir "$REHEARSAL/grafana"; cp -R "$3/config/grafana/provisioning" "$REHEARSAL/grafana/"; me="$(id -u):$(id -g)"
docker network create rehearsal
docker run -d --name gfreh-grafana --network rehearsal --network-alias grafana --user "$me" -p 127.0.0.1:23000:3000 \
  -v "$REHEARSAL/grafana:/var/lib/grafana" --add-host host.docker.internal:host-gateway \
  -e GF_PATHS_PROVISIONING=/var/lib/grafana/provisioning -e GF_SECURITY_ADMIN_PASSWORD="$(cat "$REHEARSAL/password")" \
  -e GF_SECURITY_SECRET_KEY="$(openssl rand -hex 32)" "$1"
docker run -d --name gfreh-adapter --network rehearsal --user "$me" -p 127.0.0.1:28080:8080 -v "$REHEARSAL/adapter:/config:ro" \
  -v "$REHEARSAL/grafana:/grafana" --add-host host.docker.internal:host-gateway "$2"
python3 "$here/core.py" > "$REHEARSAL/core.log" 2>&1 &
for _ in $(seq 120); do curl -fs http://127.0.0.1:23000/api/health > /dev/null && break; sleep 2; done
code=0; PATH="$here/bin:$PATH" PROOF_SERVICES="" PROOF_FOLLOWS=true python3 -I -u "$here/../proof.py" all 2>&1 | tee "$RUNNER_TEMP/proof.log" || code=$?
cat "$REHEARSAL/core.log"
python3 - "$RUNNER_TEMP/proof.log" <<'P'
"""Every step but those only a real fence answers has to pass, and the script has to reach its last line."""
import sys
lines = open(sys.argv[1]).read().splitlines()
unfenced = ("Grafana does not reach ", "with the approval taken back, Grafana does not reach the listener")
wrong = [one for one in lines if one.startswith("FAIL ") and not one[5:].startswith(unfenced)]
ended = any(one.startswith(("FAILED: ", "EVERY CHECK PASSED")) for one in lines)
print("NOT AS EXPECTED:", *(wrong or ["nothing"]), sep="\n  ")
sys.exit(0 if ended and not wrong else "::error::the proof's own steps do not hold against the real Grafana")
P
