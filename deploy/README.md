# Deploying Last One Dry on Shoal's server to the mini PC

The online game's server (ADR 0118) runs on the home mini PC as one Docker Compose stack,
`deploy/compose.yml`, beside the Godot game's (`sinking_ship`), reached only through a
Cloudflare Tunnel. No port on the machine is open to the network. Deploying is by hand, over
Tailscale SSH, never from CI.

```
game ──wss──▶ Cloudflare ──tunnel──▶ cloudflared (host) ──▶ 127.0.0.1:8131 proxy ──▶ server (/ws)
```

| Service | What it is |
|---|---|
| `server` | `last_one_dry_server` (`game/server`), run as `--bind=0.0.0.0` by a non-root user in a distroless image with no shell, its root filesystem read-only, capped at 2 CPUs and 512 MB. Published on no port, on a network with no way out: only the proxy reaches it. |
| `proxy` | nginx in front of it: `/ws` is upgraded to the server, `/healthz` answers `ok`, anything else is a 404. It keys every client on the `CF-Connecting-IP` header the tunnel forwards (trusted from the published port alone) and holds each address to **4 game connections at once** and **one new one every 10 s (6 at a go)**. The server only ever sees the proxy, so this is the per-address limit (R9); the server's own caps (`data/net/server.json`) hold the whole. Published on `127.0.0.1:8131`. |

Why a proxy, where the server could be published itself: without it every connection reaches
the server from the tunnel's one address, and a single client could hold every one of its
`max_connections`. The proxy is the Godot stack's, but for the web build it does not serve.

The image is built on the mini PC from the checkout by `deploy/Dockerfile`: Rust 1.100.1 (as
`rust-toolchain.toml` pins it) builds the server alone (`cargo build --profile dist -p server`),
and the runtime image holds the binary and `data/` (but `data/locale`, the menus' words) beside
it, all the server reads.

## What is logged where

Players' addresses are logged nowhere. Both containers log to Docker's json-file driver on
the mini PC, capped at 5 × 10 MB each and gone with the container.

| Service | What it logs |
|---|---|
| `server` | A line a thing that happened, behind its time (UTC): who said hello, came and went, by display name and connection number (`Ada (peer 3)`), each room by its code and its choices, every match's ship, seed, transcript and timings, every 10 s each running room's tick time, round trips and bandwidth. Never an address: it sees only the proxy's. |
| `proxy` | One line a request: time, method, path (never a query), status, bytes, duration; its error log only what is critical. |

## Not tested yet

These files were written on a machine without Docker and have never run. On the first deploy,
watch for:

- the `rust:1.100.1-slim-bookworm` tag existing (else the nearest `rust:1.100.1-…` one);
- the build with `--locked` (Cargo.lock as committed) and without `rust-toolchain.toml`;
- the server starting in `gcr.io/distroless/cc-debian12:nonroot` with a read-only root, and
  finding `/app/data` (its first line says `listening on ws://0.0.0.0:47923 · protocol …`);
- nginx-unprivileged starting with a read-only root (`/tmp` is its tmpfs), as the Godot stack's;
- the `10.247.48.0/29` subnet of the `edge` network colliding with another network on the host
  (`docker network ls`; change it, its `gateway`, and `set_real_ip_from` in `proxy.conf`
  together), and the published port's connections reaching the proxy from that gateway
  (`docker compose -f deploy/compose.yml logs proxy` shows none of their addresses: check
  with a `curl` from the host that a second `/ws` past the limits is answered 429).

## Once, by hand

On the mini PC (`ssh mini-pc@mini-pc`, over Tailscale):

1. Clone the repo without its art (Git LFS holds only art, none of which the server reads):

   ```sh
   GIT_LFS_SKIP_SMUDGE=1 git clone https://github.com/hanscanonico/sinking_ship_engine.git \
     ~/Documents/sinking_ship_engine
   ```

   The host needs docker with the compose plugin, and `curl`.
2. Deploy it once (below), and check it answers on the host:

   ```sh
   curl -fsS http://127.0.0.1:8131/healthz
   curl -si --max-time 2 --http1.1 http://127.0.0.1:8131/ws \
     -H 'Connection: Upgrade' -H 'Upgrade: websocket' -H 'Sec-WebSocket-Version: 13' \
     -H 'Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==' | head -1
   ```

   The first says `ok`; the second `HTTP/1.1 101 Switching Protocols` (the server then waits
   for a HELLO; `--max-time` ends it).
3. Create the subdomain in Cloudflare: Zero Trust → Networks → Tunnels → the tunnel whose
   connector runs on the mini PC itself (as the sibling sites' on `127.0.0.1` do) → Public
   Hostname → Add: subdomain **`shoal`**, domain **`vantage-ledger.com`**, path empty,
   service type **HTTP**, URL **`127.0.0.1:8131`**. WebSockets must be on for the zone
   (Network → WebSockets; on by default). The proxy routes `/ws` itself, as the Godot stack's
   does, so the whole hostname goes to it.

   `127.0.0.1` is the connector's own address: a connector in a container (the Godot stack's
   `cloudflared`) cannot reach it. Use a connector on the host, or that one's host networking.
4. From any machine: `curl -si --max-time 3 --http1.1 https://shoal.vantage-ledger.com/ws`
   with the same four headers answers `101`.

`data/net/server.json`'s `default_server_url` is `wss://shoal.vantage-ledger.com/ws`: the name
step 3 creates, which the game offers when the player has saved no other server. A new name
goes there, and in the builds released after it.

## Deploying

```sh
ssh mini-pc@mini-pc
cd ~/Documents/sinking_ship_engine
git fetch && git merge --ff-only origin/main
docker image tag last_one_dry-server last_one_dry-server:previous 2>/dev/null || true
docker compose -f deploy/compose.yml build server
docker compose -f deploy/compose.yml up -d
```

then the two checks of step 2. A deploy restarts the server: matches being played end with it
(SIGTERM closes every connection cleanly; players are told the server went). Players need the
same build as the server: a client of another protocol or data is refused at its HELLO.

## Watching it

```sh
docker compose -f deploy/compose.yml ps
docker compose -f deploy/compose.yml logs -f server        # rooms, matches, timings
docker compose -f deploy/compose.yml logs --since 1h proxy # requests, statuses
docker stats last_one_dry-server-1 last_one_dry-proxy-1    # CPU and memory against the caps
```

The server logs each running room's tick time (`tick ms mean … p95 … max …`), each player's
round trip and the snapshots' bandwidth every 10 s, and a finished match's transcript.

## Rolling back

Each deploy above tags the image that was serving as `last_one_dry-server:previous` before it
builds. To go back to it:

```sh
docker image tag last_one_dry-server:previous last_one_dry-server
docker compose -f deploy/compose.yml up -d --no-build server
```

The checkout stays on the new commit, so the next deploy builds it again: revert the commit on
`main` first to stay back. To take the stack down: `docker compose -f deploy/compose.yml down`.

## Its rules

`data/net/server.json` holds what the server lets its clients do (connections, rooms, packets,
silences), its pace and bonuses for quick games and new rooms (`fast`, `bonuses`), and the
ships its quick games play in turn (`quick_ships`; each must take `players_per_room` seats).
A private room's host chooses its own ship, scenario, seats, bots, pace and bonuses. A change
there is a deploy alone: every packet carries the hash of the match data and `net.json`, not of
these. A change to those is a release of the game with the deploy.
