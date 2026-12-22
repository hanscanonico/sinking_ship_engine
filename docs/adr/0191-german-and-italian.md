# 0191 — German and Italian

Status: accepted (2026-12-18)

Summary: German and Italian: two more catalogue pairs of the French pair's 1058 texts, written here by the model and not yet read by a speaker, places as "1." and "1º", and the tests that held French and Spanish holding all four

## Context

The game spoke English, French and Spanish: the Godot game's three. A German or an Italian
player got English, though nothing in the code holds it to three: a language is a catalogue
pair in `data/locale` and a row in `language::NAMES`.

## Decision

1. **Two more languages, German and Italian** (`de.po`, `de.unity.po`, `it.po`,
   `it.unity.po`): every text of the French pair, 1058 each, in the same order under the same
   comments. A system in either language starts in it, as French and Spanish do.
2. **They were written here, by the model**, from the English with the French and the Spanish
   beside it for sense, tone and length, one term held to one word. No German or Italian
   speaker has read them: each catalogue says so at its head.
3. **Places and numbers as each writes them**: "1." and "1º" (`Language::ordinal`), the decimal
   comma as French has it.
4. **The tests that held French and Spanish hold all four**: every text the code asks for is
   there, every placeholder kept in its order, the same texts in each catalogue, the menu's
   buttons wide enough for their words. A word that is the English one ("Scenario" in Italian)
   is held to being in the catalogue, not to differing.

## Consequences

- A text added to the code now needs four translations, or the tests fail.
- A slip of sense or tone in either is likely somewhere in two thousand texts: a speaker's
  report is a line changed in a catalogue.
- Italian names the barque by her three masts, as French does: "brigantino a palo" did not
  fit her tile.
