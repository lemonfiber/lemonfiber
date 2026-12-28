#!/bin/bash
set -euo pipefail
W=/tmp/gap; mkdir -p $W/config/qBittorrent $W/data $W/transmission $W/wg; cp .probe/*.py .probe/gate.c $W/; cd $W; umask 077; : > far.log
sudo apt-get install -y -q wireguard-tools tcpdump >/dev/null
out=$(ip route show default | awk '{print $5; exit}')
chmod 755 $W
sudo sysctl -qw net.ipv4.ip_forward=1
for n in "vpn 203.0.113" "far 198.51.100" "lan 192.168.77"; do set -- $n
  sudo ip netns add "$1"; sudo ip link add "v$1" type veth peer name eth0 netns "$1"
  sudo ip addr add "$2.1/24" dev "v$1"; sudo ip link set "v$1" up
  sudo ip -n "$1" addr add "$2.10/24" dev eth0; sudo ip -n "$1" link set eth0 up; sudo ip -n "$1" link set lo up
  sudo ip -n "$1" route add default via "$2.1"
  sudo iptables -I FORWARD 1 -i "v$1" -j ACCEPT; sudo iptables -I FORWARD 1 -o "v$1" -j ACCEPT
done
sudo sysctl -qw net.ipv6.conf.all.forwarding=1
sudo ip addr add 2001:db8:51::1/64 dev vfar nodad; sudo ip -n far addr add 2001:db8:51::10/64 dev eth0 nodad; sudo ip -n far -6 route add default via 2001:db8:51::1
sudo ip6tables -I FORWARD 1 -i vfar -j ACCEPT; sudo ip6tables -I FORWARD 1 -o vfar -j ACCEPT
sudo ip6tables -t mangle -A FORWARD -s fd77::/64 -m comment --comment six
sudo iptables -t mangle -A FORWARD -s 172.31.77.0/24 -d 192.168.77.0/24 -m comment --comment home
sudo iptables -t nat -A POSTROUTING -s 203.0.113.0/24 -o "$out" -j MASQUERADE
sudo iptables -t mangle -A FORWARD -s 172.31.77.0/24 -d 203.0.113.10 -m comment --comment wrapped
sudo iptables -t mangle -A FORWARD -s 172.31.77.0/24 -m comment --comment all
wg genkey > s; wg genkey > c; wg pubkey < s > sp; wg pubkey < c > cp
sudo install -D -m 600 s /etc/wireguard/gap.key
sudo ip -n vpn link add wg0 type wireguard
sudo ip netns exec vpn wg set wg0 listen-port 51820 private-key /etc/wireguard/gap.key peer "$(cat cp)" allowed-ips 10.64.0.2/32
sudo ip -n vpn addr add 10.64.0.1/24 dev wg0; sudo ip -n vpn link set wg0 up
sudo ip netns exec vpn sysctl -qw net.ipv4.ip_forward=1
sudo ip netns exec vpn iptables -t nat -A POSTROUTING -s 10.64.0.0/24 -o eth0 -j MASQUERADE
sudo ip netns exec vpn iptables -t mangle -A FORWARD -p tcp --tcp-flags SYN,RST SYN -j TCPMSS --clamp-mss-to-pmtu
{ echo VPN_SERVICE_PROVIDER=custom; echo VPN_TYPE=wireguard; echo WIREGUARD_ENDPOINT_IP=203.0.113.10; echo WIREGUARD_ENDPOINT_PORT=51820
  echo WIREGUARD_ADDRESSES=10.64.0.2/32; echo "WIREGUARD_PUBLIC_KEY=$(cat sp)"; echo "WIREGUARD_PRIVATE_KEY=$(cat c)"
  echo HEALTH_SERVER_ADDRESS=:9999; echo HEALTH_SMALL_CHECK_TYPE=dns; echo VPN_PORT_FORWARDING=off; } > vpn.env
printf '[LegalNotice]\nAccepted=true\n[BitTorrent]\nSession\\DHTEnabled=false\nSession\\LSDEnabled=false\nSession\\PeXEnabled=false\nSession\\DefaultSavePath=/data\n[Preferences]\nWebUI\\LocalHostAuth=false\nWebUI\\Port=8081\n' > config/qBittorrent/qBittorrent.conf
python3 - <<'P'
info = b"d6:lengthi16384e4:name3:gap12:piece lengthi16384e6:pieces20:" + bytes(range(65, 85)) + b"7:privatei1ee"
url = b"http://198.51.100.10:6969/announce"
open("config/one.torrent", "wb").write(b"d8:announce%d:%s4:info%se" % (len(url), url, info))
P
printf '{"dht-enabled":false,"lpd-enabled":false,"pex-enabled":false,"utp-enabled":false,"port-forwarding-enabled":false,"download-dir":"/data","rpc-whitelist-enabled":false,"rpc-host-whitelist-enabled":false,"rpc-bind-address":"0.0.0.0","rpc-port":9091}' > transmission/settings.json
cp config/one.torrent transmission/
{ echo WG_ENDPOINT=203.0.113.10:51820; echo WG_ADDRESS=10.64.0.2/32; echo WG_DNS=1.1.1.1; echo "WG_PEER_PUBLIC_KEY=$(cat sp)"; echo "WG_PRIVATE_KEY=$(cat c)"; } > wg.env
WG=ghcr.io/lemonfiber/wireguard@sha256:3537052f5b66816838a8a931e5e76914a45c3c3f0708c5ccf3bd1a742a646818
docker run --rm --network none --entrypoint cat $WG /etc/s6-overlay/s6-rc.d/init-lemonfiber-tunnel/run > run.was
sed 's/^say "nothing leaves but through the tunnel"/iptables -t mangle -A POSTROUTING -j TTL --ttl-set 64; ip6tables -t mangle -A POSTROUTING -j HL --hl-set 64\n&/' run.was > run.now; chmod 755 run.now; ! cmp -s run.was run.now
mkdir legacy; for t in iptables ip6tables; do printf '#!/bin/sh\nexec %s-legacy "$@"\n' $t > legacy/$t; done; chmod -R a+rX legacy; chmod 755 legacy/*
gcc -O2 -static -o gate gate.c; chmod 755 gate
printf 'iptables -t mangle -A POSTROUTING -j TTL --ttl-set 64\nip6tables -t mangle -A POSTROUTING -j HL --hl-set 64\n' > post-rules.txt; chmod 644 post-rules.txt
sudo chown -R 1000:1000 config data transmission; sudo chmod -R a+rX config data transmission
sudo ip netns exec far python3 $W/listen.py $W/far.log > listen.out 2>&1 &
sleep 2; sudo chmod a+r far.log
sudo ip netns exec vpn curl -sS -m 10 -o /dev/null -w 'the vpn reaches the internet: %{http_code}\n' https://cloudflare.com || true
docker version -f '{{.Server.Version}}'; docker compose version
python3 $W/gap.py
