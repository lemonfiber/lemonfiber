#!/bin/bash
set -uo pipefail
S=/var/run/docker.sock
stat_of(){ curl -sS -I --unix-socket $S -G --data-urlencode "path=$2" "http://d/containers/$1/archive" | tr -d '\r' | awk 'tolower($1)=="x-docker-container-path-stat:"{print $2}' | base64 -d 2>/dev/null; }
printf 'FROM alpine:3.22\nRUN mkdir /lemonfiber && ln -s /lemonfiber /app && ln -s / /up\nVOLUME /kept\n' | docker build -q -t control - >/dev/null
printf 'control\tcontrol\t/app /up/lemonfiber /plain\n' > all.tsv; cat .probe/images.tsv >> all.tsv
looked=0; linked=0; unread=0
while IFS=$'\t' read -r image who targets; do
  if [ "$image" != control ] && ! docker pull -q "$image" >/dev/null 2>why </dev/null; then echo "UNREAD $who $image: $(tail -1 why)"; unread=$((unread+1)); continue; fi
  own=$(docker image inspect -f '{{range $p, $_ := .Config.Volumes}}{{$p}} {{end}}' "$image")
  id=$(docker create --network none --entrypoint /none "$image" none </dev/null) || { echo "UNREAD $who"; unread=$((unread+1)); continue; }
  looked=$((looked+1)); found=
  for path in /lemonfiber $targets $own; do
    at=
    IFS=/ read -ra steps <<<"${path#/}"
    for step in "${steps[@]}"; do
      [ -n "$step" ] || continue
      at="$at/$step"; to=$(stat_of "$id" "$at" | jq -r '.linkTarget // empty' 2>/dev/null)
      [ -n "$to" ] && found="$found $path:($at->$to)"
    done
  done
  [ -n "$found" ] && linked=$((linked+1))
  echo "${found:+LINK }$who |$found | volumes of its own: ${own:-none}"
  docker rm -fv "$id" >/dev/null; [ "$image" = control ] || docker rmi "$image" >/dev/null
done < all.tsv
echo "looked at $looked, with a link $linked (the control is one), unread $unread"
