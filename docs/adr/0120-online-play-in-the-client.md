# 0120 — Online play in the client: one session across the screens, the server's match stepped as ours

Status: accepted (2026-12-12); amended 2026-12-12 twice; revised by 0144 (item 5: its rules asked of `Kind`)

Summary: Online play in the client: one session polled on the window's thread across the screens (Online, Room, Joining), every way out said once on the Online screen, her sinking baked on a thread of its own (amended: was a slice a frame), the host's choices on the room screen and the room's time of day, the server's match stepped by `MatchLoop` as a runner's is (same HUD, feed, plates, results), Esc pausing nothing, no skip, no replay recorded; `--server`, `--online`, `--name`, `--start-at`

Changes: revises 0118 item 9 (an online match is not recorded yet)

## Context

ADR 0118 ported the reference's net layer (`game/net`, the server). The game itself still
played offline only: no screen reached a server, and the match thread stepped a `MatchRunner`
alone. The Unity port's OnlineSession, OnlineMenu, RoomScreen, CodePicker, OnlineAutoplay and
MatchLoop's online path are what this client follows.

## Decision

1. **One session, polled on the window's thread.** `online::OnlineSession` holds the
   `RoomClient` over a `shoal_net::WebSocketTransport` from the Online screen's choice until
   the player leaves or the connection ends, polled once a frame whatever screen is up. The
   flow (`flow.rs`) stays pure: it reads a `SessionShown` each frame and asks by effects
   (`Connect`, `Session(ask)`, `HangUp`, `PlayOnline`). New states: `Online`, `Room`, `Joining`.
2. **Every way out said once, on the Online screen.** A refusal before a room, the connection
   never made, lost, or let go after a stall is a sentence there (OnlineSession's); a drop from a
   room another player still holds offers Rejoin. A refusal in a room is the room's note.
3. **Her sinking baked here, a slice a frame.** `RoomClient::bake_per_poll` is sized each frame
   to take about 20 ms (`online::BAKE_BUDGET_MS`), on the window's thread, as the room says the
   match begins. The match is taken and played at once: a seat silent past `load_timeout` is
   let go. A threaded bake needs the net crate to hand out the config it bakes: not yet.
4. **The server's match stepped as ours.** `MatchLoop` steps a `Stepper`: a runner here, or
   `match_loop::Remote` (a `RemoteMatch`, the view's seats read into a `MatchState` each beat,
   the local seat's corrections drawn away by `CorrectionSmoother`). The HUD, the feed, the
   plates, the results and the eye's room are made from either (`Shows`), so an online match
   looks as an offline one does. Its seats are named as the room listed them.
5. **Nothing stands still online.** Esc brings up the pause's plate ("Still playing", Leave
   match) but pauses nothing; there is no pace and no Skip to result. The out plate offers Keep
   watching and Leave room; the results Back to room (the session outlives the match) and Leave
   room. An online match is not recorded: its log is the server's (a later ADR may record it).
6. **The room's words are the shell's.** `room_text` moves from `drawing` to `shell`, over
   `net::RoomRoster`; the Online screen and the room screen are models in `shell`
   (`online_menu`, `room_screen`, `online_link`), drawn by `menus.rs`.
7. **Played by scripts.** `--server URL`, `--online quick|create|CODE`, `--name NAME` and (dev)
   `--start-at N` take a run straight onto a server (OnlineAutoplay's role); a playtest's
   `online` command does it mid-script, `--autopilot` playing the seat.

## Consequences

The main menu has a third row, Play online: its look changes. A big ship's bake on one thread
may be slow against `load_timeout` (30 s); watch it in playtests.

## Amendment (2026-12-12): her bake on a thread, the host's choices, the room's time of day

Over ADR 0118's second amendment (protocol 14, the host's choices in CHOICES, ROSTER, BEGIN):

- Item 3 is superseded. The titanic's bake took 17 s of CPU at fast pace (ci profile), and at
  a 20 ms slice a frame it could outlast `load_timeout`. `RoomClient::bake_on_thread` now bakes
  each match's sinking on a thread of its own, as the server's rooms do (`room::Baking`):
  `poll` only looks in, the digest is held to BEGIN's when it is done, and a bake that panics
  is TIMELINE, so the match is refused and the game goes on. The game's session bakes so. A
  test's session bakes whole in its poll, as before (`bake_per_poll`).
- The room screen shows the room's match beside the room: ship, a scenario where one is
  chosen, seats, bots, time of day and rules. A private room's host changes them while it
  waits, on the offline menu's fields (`MainMenu`; no seed, no crowd, no scenario: the offline
  menu has none). Each change is sent with `RoomClient::choose`. The fields follow the room's
  roster again when the server answers otherwise, a refused CHOICES among those answers. The
  room holds the seats chosen, its bots in those nobody plays.
- A room's match is drawn in the time of day its host chose (`RoomClient::played`), over the
  player's own setting and `--time`; the player's own comes back when the match ends.

## Amendment (2026-12-12): reviews of the first playtest

- Item 5 revises ADR 0118 item 9: an online match is not recorded yet.
- A room's time of day holds for the whole match, whatever settings are applied, and only an
  online match's end gives the player's own back. An online match runs at 1x whatever
  `--speed` asks (ADR 0118 item 6), logged once.
- Away is said only when this game's own frames stalled past the server's silence_timeout
  within 3 s of the drop (OnlineSession's AwayGraceMs). Otherwise a TIMEOUT is its own refusal
  and a drop is Lost.
- Bad online data (server or net rules) costs online play only: the Online screen says so, and
  the offline game is as before. The net rules and the bots' profiles are read once, and the
  host's fields are the main menu's, copied, with no file read per roster.
- The Online screen has a server field (OnlineMenu's), kept in the settings (`serverUrl`, ""
  for the rules' `default_server_url`), so LAN play needs no `--server`.
- Online the key help says the pause key opens the menu, as nothing pauses.
- No Copy code on the room screen, and no paste from the clipboard into the code's slots. No
  clipboard crate is in the tree, and winit 0.30 has none. arboard's Windows backend
  (clipboard-win) is BSL-1.0, which `deny.toml` does not allow.
