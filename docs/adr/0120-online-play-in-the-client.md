# 0120 — Online play in the client: one session across the screens, the server's match stepped as ours

Status: accepted (2026-12-12)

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
