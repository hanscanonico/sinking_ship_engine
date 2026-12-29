# 0592 — A key is named as the keyboard prints it

Status: accepted (2026-12-28); extended by 0606

Summary: The hints, the settings and the tips name a key by what the keyboard in use prints on it (`shoal_app::key_mark`, `Marks`): "ZQSD" on an AZERTY keyboard, not "WASD"; where a key lies still decides what it does, and scripted runs keep a US keyboard's names

## Context

A key is read by where it lies, so WASD is the same four keys on every keyboard. They were also
named by where they lie, as a US keyboard prints them. On an AZERTY keyboard the game said
"WASD" and "Q / E" for keys that print Z, Q, S, D and A, E: whoever pressed the letters named
walked the wrong way. A key chosen in the settings was shown the same way ("M" as ";"). The Unity
game asks the system for the name; this one never did.

The free eye's line chose its words by comparing the key's name with "Q" and "E".

## Decision

1. `shoal_app::key_mark` asks Windows what a key types unshifted on the layout in use. On other
   systems it says nothing, and the US names stay.
2. The client takes the marks of the letters and the signs (`Marks::of_keyboard`) as it starts and
   each time its window comes to the front. A digit's key keeps its digit: AZERTY types "&" on the
   key marked 1. Marks that are not Latin are left out, since the font does not draw them.
3. `KeyBindings::words` names every action from its keys. It also tells what the free eye's own
   keys print (`KeyWords::flying`), and whether they switch the eyes too (`switch_flies`), by the
   keys and not by their names.
4. A scripted run keeps the US names, so a shot or a playtest is the same on every machine.

## Consequences

- The file of the keys is not changed: it names keys by where they lie.
- "R" (play again) is still named in the texts themselves. It prints R on the layouts of the
  game's five languages.
- A layout switched while the game stays in front is seen the next time it comes to the front.
