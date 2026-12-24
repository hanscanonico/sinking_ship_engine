# 0240 — A room knows the windows made for its house

Status: accepted (2026-12-19); revised by 0428 (windows set room by room)

Summary: A room knows the windows made for its house: the windows made where her data sets no light (`house_trim::house_windows`, one list read by `PortFittings` and by `wall_dresser::glass`) are glass to the families that dress a room's walls, so nothing is hung across them and a cabin curtains them (the Titanic: 221 more windows curtained, some 60 parts that stood across one set elsewhere or left out; her purser's racks hung across his window)

## Context

A house on her open decks whose wall her data gives no light gets windows made for it, one each
1.6 m (`house_trim::windows`, ADR 0038), hung on both faces of the wall by `PortFittings`.

The families that dress a room's walls (`CabinFittings`, `PublicFittings`, `ServiceFittings`,
`RoomDressing`) keep their pieces clear of the room's glass, and a cabin hangs its curtains by
it. Their glass came from `wall_dresser::glass`, which read her data's openings alone: a made
window was no glass to them. Seen in her purser's office, where two racks of pigeonholes hung
across the window, its brass frame showing through their shelves; her first-class staterooms
on the boat deck had windows with no curtains, a washstand's mirror set against one.

## Decision

One list of the made windows, `house_trim::house_windows`, read by `PortFittings`, which hangs
them, and by `wall_dresser::glass`, which adds them after her data's lights, each as a pane of
the room it looks into. `Survey::panes` takes the layout's `indoors` to find them, as every
family of one `Fittings` shares it.

## Consequences

- On the Titanic 221 more windows get their curtains (20 to 241), and what stood across a made
  window is set elsewhere or left out, some 60 parts fewer in all: 11 coats, 10 lockers, 11
  mirrors, 4 racks of pigeonholes, 4 pilasters, 4 sconces, 3 washstands, 3 folded berths, a
  notice board and its clock among them. The steamer loses one piece of her service rooms. The
  other ships are drawn as before.
- The room check counts as before (229 findings, 222 on the Titanic): no cabin lost its berth.
- A test holds that a room's glass includes the windows made for its house
  (`a_room_knows_the_windows_made_for_its_house`).
- Without `indoors` (a bare `Fittings` in a test) no window is made and none is known, as before.
