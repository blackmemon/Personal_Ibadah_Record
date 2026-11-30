# 0005 – Look B (owner-approved) and fonts

**Status:** accepted by the owner (the supplied HTML and `design.md` are the reference). Look B replaces the default black / navy / white and Pragati Narrow
with emerald / cream / gold and Poppins (text) + Cinzel (headings), all SIL OFL, embedded in the WASM (no outside requests).
Only the values in `frontend/src/theme/` differ from Look A; components are unchanged. Contrast of every text pair is checked by a unit test (WCAG AA).
The original page's sky and clouds background was not carried over (it needs images/effects the canvas renderer draws poorly).
