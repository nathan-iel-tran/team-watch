# Font sources

Both families are under the SIL Open Font License 1.1; the licence texts are `OFL-Inter.txt` and `OFL-IBM-Plex-Mono.txt`, copied unchanged from the releases below.

| File | Source release | Notes |
|---|---|---|
| `Inter-Regular.subset.woff2`, `Inter-Medium.subset.woff2`, `Inter-SemiBold.subset.woff2` | Inter 4.1, release asset `Inter-4.1.zip` (sha256 `9883fdd4a49d4fb66bd8177ba6625ef9a64aa45899767dde3d36aa425756b11e`), files `web/Inter-{Regular,Medium,SemiBold}.woff2` | Subset with fonttools `pyftsubset` to U+0020-007E, U+00A0-00FF, U+2013-2014, U+2018-2019, U+201C-201D, U+2022, U+2026, U+2190-2193 and U+2265, keeping the `kern`, `tnum` and `case` features. About 13 KB each, from 111 KB. Inter has no Reserved Font Name. |
| `IBMPlexMono-Regular-Latin1.woff2`, `IBMPlexMono-Medium-Latin1.woff2` | IBM Plex Mono 2.5.0, release asset `ibm-plex-mono.zip` (sha256 `6d23f01257663d8cc49a0d64c22ced630b79e0e2a0ac08a0da86e9a38bbc481c`), files `fonts/split/woff2/IBMPlexMono-{Regular,Medium}-Latin1.woff2` | Used as released: the official Latin 1 split, so the Reserved Font Name "Plex" is not touched by any modification. |

The mono face is used for digits, `#` refs, repo names, the countdown and the `?` that marks an unknown value (`.unknown-mark`, `.empty-mark`, and the countdown when its tick is unknown), none of which need characters outside Latin 1. `≥` and a `?` inside a sentence are set in Inter.
