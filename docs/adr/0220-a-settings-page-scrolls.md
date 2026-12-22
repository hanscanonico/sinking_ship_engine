# 0220 — A settings page scrolls

Status: accepted (2026-12-18)

Summary: A settings page scrolls: its rows shown in what the screen leaves, the rest reached by the wheel or after the focus of the keys or a pad, a thumb saying where; the keys' two columns do not scroll and a test holds every plate inside 1280 by 720

## Context

A settings page stood whole in its plate, the plate centred on the screen. The pages have
grown (brightness, ADR 0209; brace and grab by one press, ADR 0210; the sticks, ADR 0215): at
the smallest screen the menus are laid out for, 1280 by 720 logical pixels (ADR 0193), the
tallest stood 702 high, and a test held every page to that. One more row would have failed
it, with nowhere for a new setting to go. In a window lower than that screen the plate
already ran off the top and bottom.

## Decision

1. A settings page's rows are shown in what the screen leaves: the plate keeps 8 logical
   pixels from the screen's top and bottom, and the rows take the height left once the title,
   the tabs, the language's row and the buttons have theirs (three rows at the least).
2. Rows past that are scrolled: by the wheel, a row a notch, and after the focus, so the row
   the keys or a pad reach is brought into view. The focus is followed once, when it moves:
   the wheel is free again after. A thumb on the page's right says where it stands; the rows
   leave its width free.
3. Each page starts from its top, and so does the settings opened again.
4. The keys' and the pad's pages stand in two columns and do not scroll. A test holds them,
   and every page's plate, inside the smallest screen in each language and quality preset.
5. A page that fits is drawn as before, to the pixel: no clip, no thumb.

## Consequences

- A setting more no longer needs a page of its own or a row taken away.
- `shoal_ui::Ui::focused` says which control holds the focus while a frame is built.
- Checked by tests (the wheel, its ends, the focus followed once, a page's change) and on the
  GPU in a 1024 by 480 window: the Graphics page scrolled to Brightness and Time of day as
  the pad's focus reached them. Not checked: a real wheel, and a pointer dragging the thumb,
  which does nothing.
