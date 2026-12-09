# English Dictionary Tooling Artifacts (Generated)

## Overview

This directory contains **generated tooling artifacts, not runtime data**.

`common_2chars.txt` … `common_8chars.txt` are the human-readable text side of the
English-dictionary pipeline driven by [`scripts/manage_dict.py`](../../../../scripts/manage_dict.py).
Their engine-side binary counterparts are
`core/src/infrastructure/adapters/validation/english/data/common_2chars.bin` …
`common_8chars.bin`.

Both sides are produced/refreshed by the dictionary tooling:

| Command | Effect on these artifacts |
| ------- | ------------------------- |
| `manage_dict.py sync` (also run by `add` / `remove` / `update`) | Regenerates every `.bin` from the whitelist plus these `.txt` files, then rewrites the `.txt` files from the `.bin` files |
| `manage_dict.py reverse-sync` | Rewrites the `.bin` files from the `.txt` files (skips lengths whose `.txt` file is absent) |

## These are not used by the runtime

Since v2.0.11 the engine performs **phonotactic-only English detection** and does **not**
load these files. `rg 'common_[2-8]chars' core/src` returns no references — only this
documentation and the tooling mention them. Runtime English detection uses:

- the 18k-word merged list `core/src/data/english_dict_merged.txt` (compiled in via
  `include_str!` and wrapped by `EnglishDictAdapter`), and
- phonotactic analysis (`core/src/infrastructure/adapters/validation/english/phonotactic.rs`).

## Release-note reconciliation

`.release-notes/release_note_2.0.13.md` (see also `CHANGELOG.md`, PR #65) records the
deletion of the **original full dictionaries** — `common_2chars.txt` …
`common_16chars.txt` (~85k words), their 15 `.bin` counterparts, and
`core/data/EnglishWords.txt` — after the switch to phonotactic-only detection. Those large
legacy dictionaries remain deleted (note that the 9-16 length range is still absent).

The small files present today are **regenerated tooling outputs** of the current
`manage_dict.py` workflow (currently derived from `scripts/dict_config/whitelist.txt`).
They are kept in the tracked tree deliberately as **explicit `manage_dict.py` tooling
artifacts**. The historical release note is never edited; this section documents why both
statements are true: the original dictionaries were deleted, and the current files are
tool-generated artifacts rather than engine data.

## Binary format

The `.bin` files store words as little-endian `u16` key codes, sorted by key sequence for
efficient binary search. The key map lives in `scripts/generate_binary_dict.py` (`KEY_MAP`)
and its inverse in `scripts/decode_dictionary.py` (`KEY_MAP_INV`).

## Regenerating

```bash
# whitelist/blacklist driven (text + binaries)
./scripts/manage_dict.py sync

# text -> binaries only
./scripts/manage_dict.py reverse-sync
```

## See Also

- [Dictionary Management Guide](./GUIDE.md)
- [Engine v2 English Detection](../engine_v2/english.md)
