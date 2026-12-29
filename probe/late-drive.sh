#!/usr/bin/env bash
# A container started over an empty mount point, and the drive that turns up after it.
set -euo pipefail
at="$(mktemp -d)"; root="$at/media"; disk="$at/disk.img"; name=late-drive
mkdir "$root"
clean() { docker rm -fv "$name" >/dev/null 2>&1 || true; sudo umount "$root" 2>/dev/null || true; }
trap clean EXIT
image=busybox:1.37
seen() { docker exec "$name" stat -c %d:%i /data; }
here() { stat -c %d:%i "$root"; }
held() { echo "== $1"; [ "$2" = "$3" ] || { echo "RED: got '$2', wanted '$3'"; exit 1; }; echo "ok: $2"; }
truncate -s 64M "$disk"; mkfs.ext4 -q -F "$disk"
docker version --format 'engine {{.Server.Version}}'
docker run -d --name "$name" --user "$(id -u):$(id -g)" -v "$root:/data" "$image" sleep 3600 >/dev/null
docker inspect "$name" --format 'propagation of the mount: {{range .Mounts}}{{.Propagation}}{{end}}'
held "before the drive, both see one folder" "$(seen)" "$(here)"
sudo mount -o loop "$disk" "$root"; sudo chown "$(id -u):$(id -g)" "$root"
echo "== the drive is there: this machine sees $(here), the container sees $(seen)"
docker exec "$name" sh -c 'echo film > /data/film'
held "what the container writes after the drive came is on the drive" "$([ -e "$root/film" ] && echo yes || echo no)" no
held "the two differ, as stat says inside and out" "$([ "$(seen)" = "$(here)" ] && echo same || echo other)" other
docker restart -t 5 "$name" >/dev/null
held "after a restart both see the drive" "$(seen)" "$(here)"
docker exec "$name" sh -c 'echo film > /data/after'
held "what it writes after the restart is on the drive" "$([ -e "$root/after" ] && echo yes || echo no)" yes
docker stop -t 5 "$name" >/dev/null; sudo umount "$root"
held "the first film lies in the folder underneath" "$(cat "$root/film")" film
echo "ALL HELD"
