# 0361 — A blow draws a cry, and women have their own voices

Status: accepted (2026-12-22); revises 0178, 0352

Summary: A blow draws a cry, and women have their own voices: `CueKind::Hurt`, made by the mix from the blow; `women` in a cue of `soundkit.json`; 20 takes cut to one loudness, none holding a word; five more men's efforts left out, worse in a match though as good alone

Changes: revises 0178, 0352

## Context

Four grunts of one man served every voice aboard: the shove winding up, the jump, and what a blow
knocks out of the seat it lands on, some hundreds of times a match. A woman had them raised by a third.
ADR 0352 said no CC0 set of a woman's was found; there was none so named, but FSD50K holds women's grunts,
gasps and cries under other names.

## Decision

1. **A blow draws a cry** (`CueKind::Hurt`, the cue `hurt`): 8 takes of men struck, 6 of women. The mix
   makes it from the blow (`MatchSound::under`), at the odds a grunt had; the match plans no cue for it.
2. **A cue may have takes for women** (`women` in `soundkit.json`), heard for a woman's seat at that seat's
   own pitch, with no raising. `grunt` has 6 and `hurt` 6. A breath has none, and stays a man's raised.
3. **All voices are cut to one loudness** (`VOICES` in `tools/make_foley.py`): matched by their peaks, the
   women's cries stood 5 dB over the rest.
4. No take holds a word: each was put through a speech recogniser as cut, and one that said "no" was left out.

## Consequences

- Judged over six matches on four ships, the same matches before and after, by the model of ADR 0351 (1 to
  10): the cries cost nothing (-0.005 ± 0.003), the women's takes with them next to nothing (-0.03 ± 0.01).
- **Tried and left out**: five more efforts by three other men. Each scored about as well as the old four
  alone, and worse in a match (-0.02 to -0.06 a man). Take a voice by the matches it is heard in, not by itself.
- Tried and without effect: voices carrying 18 m, not 30; all voices 1 to 2.5 dB lower.
- The same model likes a match best with no voices at all (+0.09), so it cannot say whether a cry is worth
  hearing: that a blow should hurt is a choice, made here without anyone having heard it.
- All but one of the women's takes are one woman's, told apart by pitch alone.
