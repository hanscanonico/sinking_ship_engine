# Deploying Last One Dry on Shoal's server to the mini PC

The online game's server (ADR 0118) runs on the home mini PC as one Docker Compose stack,
`deploy/compose.yml`, beside the Godot game's (`sinking_ship`) and built as it is, reached only
through a Cloudflare Tunnel of its own. No port on the machine is open to the network. Deploying is by hand, over
Tailscale SSH, never from CI.

```
game ──wss──▶ Cloudflare ──tunnel──▶ cloudflared ──▶ proxy ──▶ server (/ws)
```

| Service | What it is |
|---|---|
| `server` | `last_one_dry_server` (`game/server`), run as `--bind=0.0.0.0` by a non-root user in a distroless image with no shell, its root filesystem read-only, capped at 2 CPUs and 1.5 GB (ADR 0129). Published on no port, on a network with no way out: only the proxy reaches it. |
| `proxy` | nginx in front of it: `/ws` is upgraded to the server, `/healthz` answers `ok`, anything else is a 404. It keys every client on the `CF-Connecting-IP` header the tunnel forwards (trusted from `cloudflared`'s address alone) and holds each address to **8 game connections at once** (a room's worth) and **one new one every 10 s (8 at a go)**. The server only ever sees the proxy, so this is the per-address limit (R9); the server's own caps (`data/net/server.json`) hold the whole. Published on `127.0.0.1:8131`, for checks from the host. |
| `cloudflared` | The tunnel (`cloudflare/cloudflared`, pinned by digest as the Godot stack's), reading its token from `deploy/.env`, at `10.247.48.6` on the `edge` network: outside the range Docker hands out by itself, so no other container takes it. |

Why a proxy, where the server could be published itself: without it every connection reaches
the server from the tunnel's one address, and a single client could hold every one of its
`max_connections`. The proxy is the Godot stack's, but for the web build it does not serve.

The image is built on the mini PC from the checkout by `deploy/Dockerfile`: rustup installs the
Rust `rust-toolchain.toml` names (its minimal profile, without the file's rustfmt and clippy),
which builds the server alone (`cargo build --profile dist -p server`), and the runtime image
holds the binary and `data/` (but `data/locale`, the menus' words) beside it, all the server
reads. Every service runs with a read-only root, no capabilities, and capped memory, CPUs and
processes (`deploy.resources.limits`).

## What is logged where

Players' addresses are logged nowhere. Both containers log to Docker's json-file driver on
the mini PC, capped at 5 × 10 MB each and gone with the container.

| Service | What it logs |
|---|---|
| `server` | A line a thing that happened, behind its time (UTC): who said hello, came and went, by display name and connection number (`Ada (peer 3)`), each room by its code and its choices, every match's ship, seed, transcript and timings, every 10 s each running room's tick time, round trips and bandwidth. Never an address: it sees only the proxy's. |
| `proxy` | One line a request: time, method, path (never a query), status, bytes, duration; its error log only what is critical. |
| `cloudflared` | Its connections to Cloudflare. |

## Not tested yet

These files were written on a machine without Docker and have never run. On the first deploy,
watch for:

- rustup installing the toolchain `rust-toolchain.toml` names, and the build with `--locked`
  (Cargo.lock as committed);
- rustc itself: 1.99 and 1.100.1 segfault in LLVM's register allocator on Linux at opt-level 3
  (Cargo.toml's `[profile.ci]`, commit 789017f), building the game client crate
  (`last_one_dry`). The server does not build it, but should rustc crash all the same, build at
  opt-level 2 as CI does on Linux, its other settings the shipped `dist` profile's (no debug
  assertions): `docker compose -f deploy/compose.yml build --build-arg OPT_LEVEL=2 server`;
- `cloudflared` starting with a read-only root and no capabilities (as the Godot stack's);
- the server starting in `gcr.io/distroless/cc-debian12:nonroot` with a read-only root, and
  finding `/app/data` (its first line says `listening on ws://0.0.0.0:47923 · protocol …`);
- nginx-unprivileged starting with a read-only root (`/tmp` is its tmpfs), as the Godot stack's;
- the `10.247.48.0/29` subnet of the `edge` network colliding with another network on the host
  (`docker network ls`; change it, its `ip_range`, `gateway`, `cloudflared`'s address and
  `set_real_ip_from` in `proxy.conf` together), and the per-address limits holding through the
  tunnel (`docker compose -f deploy/compose.yml logs proxy` shows no addresses: open a ninth
  `/ws` at once from one machine through `shoal.vantage-ledger.com` and see it answered 429);
- the server's threads within its `pids` limit (`docker stats` shows its PIDs) at a full
  server: a thread a socket.

## Once, by hand

On the mini PC (`ssh mini-pc@mini-pc`, over Tailscale):

1. Clone the repo without its art (Git LFS holds only art, none of which the server reads):

   ```sh
   GIT_LFS_SKIP_SMUDGE=1 git clone https://github.com/hanscanonico/sinking_ship_engine.git \
     ~/Documents/sinking_ship_engine
   ```

   The host needs docker with the compose plugin, and `curl`.
2. Create the tunnel, as the Godot stack's `sinking-ship` was: in the Cloudflare dashboard,
   Zero Trust → Networks → Tunnels → Create a tunnel → Cloudflared, named **`shoal`**. Copy
   the token from the docker command it shows into `deploy/.env`:

   ```sh
   cd ~/Documents/sinking_ship_engine
   cp deploy/.env.example deploy/.env && chmod 600 deploy/.env
   nano deploy/.env    # CLOUDFLARE_TUNNEL_TOKEN=…
   ```

   Then add the tunnel's public hostname: subdomain **`shoal`**, domain
   **`vantage-ledger.com`**, path empty, service type **HTTP**, URL **`proxy:8080`**.
   WebSockets must be on for the zone (Network → WebSockets; on by default). The proxy routes
   `/ws` itself, so the whole hostname goes to it. The stack's own `cloudflared` runs the
   tunnel: nothing on the host is needed, nor the Godot stack's connector.
3. Deploy it once (below), and check it answers on the host:

   ```sh
   curl -fsS http://127.0.0.1:8131/healthz
   curl -si --max-time 2 --http1.1 http://127.0.0.1:8131/ws \
     -H 'Connection: Upgrade' -H 'Upgrade: websocket' -H 'Sec-WebSocket-Version: 13' \
     -H 'Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==' | head -1
   ```

   The first says `ok`; the second `HTTP/1.1 101 Switching Protocols` (the server then waits
   for a HELLO; `--max-time` ends it). `docker compose -f deploy/compose.yml logs cloudflared`
   says `Registered tunnel connection` once the tunnel is up.
4. From any machine: `curl -si --max-time 3 --http1.1 https://shoal.vantage-ledger.com/ws`
   with the same four headers answers `101`.

`data/net/server.json`'s `default_server_url` is `wss://shoal.vantage-ledger.com/ws`: the name
step 2 creates, which the game offers when the player has saved no other server. A new name
goes there, and in the builds released after it.

## The key it reads the repo with

The mini PC fetches with a key that reads this repo and nothing else (set up 2026-12-29), so it goes
on when the repo is private, whatever becomes of the `gh` login there. To make it again, on the mini
PC:

```sh
ssh-keygen -t ed25519 -N '' -C 'mini-pc, reads only' -f ~/.ssh/sinking_ship_engine
cat ~/.ssh/sinking_ship_engine.pub
```

Add that line on GitHub (the repo's Settings → Deploy keys → Add deploy key), "Allow write access"
left off. Then, on the mini PC:

```sh
cd ~/Documents/sinking_ship_engine
git remote set-url origin git@github.com:hanscanonico/sinking_ship_engine.git
git config core.sshCommand 'ssh -i ~/.ssh/sinking_ship_engine -o IdentitiesOnly=yes'
git fetch
```

## Deploying

```sh
ssh mini-pc@mini-pc
cd ~/Documents/sinking_ship_engine
git fetch && git merge --ff-only origin/main
docker image tag last_one_dry-server last_one_dry-server:previous 2>/dev/null || true
docker compose -f deploy/compose.yml build server
docker compose -f deploy/compose.yml up -d
```

then the two checks of step 3. A deploy restarts the server: matches being played end with it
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
A private room's host chooses its own ship, scenario, seats, bots, pace, bonuses and time of day
(`time_of_day` the server's for quick games and new rooms); the seed is always the server's.
Every packet carries the hash of every file under `data/` but `locale/` and `net/server.json`,
with the build's sim and protocol: a client of other data is refused at its HELLO. So any
change to `data/` but `net/server.json` is a release of the game with the deploy; the server's
own rules (`net/server.json`) are tuned with a deploy alone.
