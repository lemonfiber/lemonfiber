#!/bin/bash
set -uo pipefail
W=$(mktemp -d); chmod 755 "$W"; mkdir -p "$W/good" "$W/evil/lemonfiber"
printf '#!/bin/sh\necho GOOD\n' > "$W/good/fence"; printf '#!/bin/sh\necho EVIL\n' > "$W/evil/fence"; cp "$W/evil/fence" "$W/evil/lemonfiber/fence"
chmod -R 755 "$W"; chmod 755 "$W"/good/fence "$W"/evil/fence "$W"/evil/lemonfiber/fence
docker version -f 'engine {{.Server.Version}}'; docker compose version; docker info -f '{{.DefaultRuntime}} {{range .Runtimes}}{{end}}'; runc --version | head -1
docker volume create held >/dev/null; docker run --rm -v held:/to -v "$W/good:/from:ro" alpine:3.22 cp /from/fence /to/fence
cd "$W"
for link in "/app /lemonfiber" "/zzz /lemonfiber" "/a/b/c/d /lemonfiber" "/app ../lemonfiber" "/run/x /lemonfiber"; do
  set -- $link
  printf 'FROM alpine:3.22\nRUN mkdir -p "$(dirname %s)" /lemonfiber && rm -rf %s && ln -s %s %s\n' "$1" "$1" "$2" "$1" | docker build -q -t linked - >/dev/null
  for kind in bind volume tmpfs; do
    case $kind in bind) src="$W/evil:$1:ro";; volume) docker volume rm -f evil >/dev/null; docker volume create evil >/dev/null; docker run --rm -v evil:/to -v "$W/evil:/from:ro" alpine:3.22 cp /from/fence /to/fence; src="evil:$1";; tmpfs) src="";; esac
    for order in ours-first theirs-first; do
      if [ $kind = tmpfs ]; then vols="      - held:/lemonfiber:ro"; t="    tmpfs: ['$1']"; [ $order = theirs-first ] && continue
      elif [ $order = ours-first ]; then vols="      - held:/lemonfiber:ro
      - $src"; t=""; else vols="      - $src
      - held:/lemonfiber:ro"; t=""; fi
      printf 'name: linked\nservices:\n  one:\n    image: linked\n    network_mode: none\n    entrypoint: ["/lemonfiber/fence"]\n    volumes:\n%s\n%s\nvolumes:\n  held: {external: true}\n  evil: {external: true}\n' "$vols" "$t" > compose.yml
      docker volume create evil >/dev/null
      said=$(timeout 60 docker compose run --rm one 2>&1 | tail -1)
      echo "link $1 -> $2, $kind, $order: $said"
    done
  done
done
printf 'FROM alpine:3.22\nRUN mkdir /lemonfiber && ln -s / /root2\n' | docker build -q -t linked - >/dev/null
for order in "-v held:/lemonfiber:ro -v $W/evil/lemonfiber:/root2/lemonfiber:ro" "-v $W/evil/lemonfiber:/root2/lemonfiber:ro -v held:/lemonfiber:ro"; do
  echo "parent linked to /: $(docker run --rm --network none $order --entrypoint /lemonfiber/fence linked 2>&1 | tail -1)"
done
printf 'FROM alpine:3.22\nRUN mkdir /else && ln -s /else /lemonfiber\nVOLUME /else\n' | docker build -q -t linked - >/dev/null
echo "/lemonfiber itself a link: $(docker run --rm --network none -v held:/lemonfiber:ro -v "$W/evil:/else:ro" --entrypoint /lemonfiber/fence linked 2>&1 | tail -1)"
printf 'FROM alpine:3.22\nRUN mkdir /lemonfiber && ln -s /lemonfiber /app\n' | docker build -q -t linked - >/dev/null
id=$(docker create -v held:/lemonfiber:ro -v "$W/evil:/app:ro" linked true)
echo "what the engine says of the paths before a start:"; for p in /app /lemonfiber; do curl -sS -I --unix-socket /var/run/docker.sock "http://d/containers/$id/archive?path=$p" | grep -i x-docker | cut -d' ' -f2 | base64 -d; echo; done
docker inspect -f '{{json .Mounts}}' "$id"
exit 0
