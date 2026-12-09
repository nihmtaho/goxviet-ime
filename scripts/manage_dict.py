#!/usr/bin/env python3
"""Manage the GoxViet dictionary (whitelist / blacklist + generated artifacts).

Generated artifacts
-------------------
Every mutating command (`add`, `remove`, `update`) and `sync` regenerates the
``common_2..8chars`` artifacts via ``generate_binary_dict.py`` and
``decode_dictionary.py``:

* text side  -> ``.docs/features/core-engine/data/common_{2..8}chars.txt``
* binary side -> ``core/src/infrastructure/adapters/validation/english/data/common_{2..8}chars.bin``

``reverse-sync`` goes the other way (text -> binary) and skips any length whose
text file is absent.

Runtime note
------------
These files are *tooling artifacts*, not engine data. Since v2.0.11 the engine
uses phonotactic-only English detection plus ``core/src/data/english_dict_merged.txt``
and does not load the ``common_*chars`` files. They are kept in the tracked tree
deliberately as explicit ``manage_dict.py`` tooling artifacts; the v2.0.13 release
note records the deletion of the earlier full dictionaries and is intentionally
not edited. See ``.docs/features/core-engine/data/README.md`` for the reconciliation.
"""

import sys
import os
import subprocess
import argparse
import struct

# Config paths
WHITELIST_PATH = "scripts/dict_config/whitelist.txt"
BLACKLIST_PATH = "scripts/dict_config/blacklist.txt"

# Key mapping from keys.rs (must match generate_binary_dict.py)
KEY_MAP = {
    'a': 0, 's': 1, 'd': 2, 'f': 3, 'h': 4, 'g': 5, 'z': 6, 'x': 7, 'c': 8, 'v': 9,
    'b': 11, 'q': 12, 'w': 13, 'e': 14, 'r': 15, 'y': 16, 't': 17,
    'o': 31, 'u': 32, 'i': 34, 'p': 35, 'l': 37, 'j': 38, 'k': 40, 'n': 45, 'm': 46
}

def read_list(path):
    if not os.path.exists(path):
        return set()
    with open(path, 'r', encoding='utf-8') as f:
        return {line.strip().lower() for line in f if line.strip()}

def write_list(path, words):
    # Sort for consistency
    sorted_words = sorted(list(words))
    with open(path, 'w', encoding='utf-8') as f:
        for w in sorted_words:
            f.write(w + "\n")

def get_word_key_sequence(word):
    seq = []
    for c in word.lower():
        if c in KEY_MAP:
            seq.append(KEY_MAP[c])
        else:
            return None # Invalid char
    return seq

def add_words(words):
    whitelist = read_list(WHITELIST_PATH)
    blacklist = read_list(BLACKLIST_PATH)

    modified = False
    for w in words:
        w = w.lower()
        if w not in whitelist:
            whitelist.add(w)
            modified = True
            print(f"Added '{w}' to whitelist.")

        if w in blacklist:
            blacklist.remove(w)
            # Must write blacklist update too
            write_list(BLACKLIST_PATH, blacklist)
            print(f"Removed '{w}' from blacklist.")

    if modified:
        write_list(WHITELIST_PATH, whitelist)
    return modified

def remove_words(words):
    whitelist = read_list(WHITELIST_PATH)
    blacklist = read_list(BLACKLIST_PATH)

    modified = False
    for w in words:
        w = w.lower()
        if w not in blacklist:
            blacklist.add(w)
            modified = True
            print(f"Added '{w}' to blacklist.")

        if w in whitelist:
            whitelist.remove(w)
            write_list(WHITELIST_PATH, whitelist)
            print(f"Removed '{w}' from whitelist.")

    if modified:
        write_list(BLACKLIST_PATH, blacklist)
    return modified

def regenerate():
    print("\nRegenerating dictionary binaries...")
    try:
        subprocess.run(["python3", "scripts/generate_binary_dict.py"], check=True)
    except subprocess.CalledProcessError:
        print("Error: Failed to regenerate dictionary.")
        sys.exit(1)

    print("\nSyncing documentation...")
    try:
        # Use existing decode script logic
        import scripts.decode_dictionary as decode_script
        decode_script.main()
    except ImportError:
        # Fallback if running as script from root
        try:
            subprocess.run(["python3", "scripts/decode_dictionary.py"], check=True)
        except subprocess.CalledProcessError:
            print("Error: Failed to sync documentation.")
            sys.exit(1)

def reverse_sync():
    print("\nReverse syncing: Docs (.txt) -> Binaries (.bin)...")

    docs_dir = ".docs/features/core-engine/data"
    bin_dir = "core/src/infrastructure/adapters/validation/english/data"

    if not os.path.exists(docs_dir):
        print(f"Error: Docs directory not found at {docs_dir}")
        return

    os.makedirs(bin_dir, exist_ok=True)

    # We generally only care about 2-8 chars for the engine
    for length in range(2, 9):
        txt_name = f"common_{length}chars.txt"
        bin_name = f"common_{length}chars.bin"

        txt_path = os.path.join(docs_dir, txt_name)
        bin_path = os.path.join(bin_dir, bin_name)

        if not os.path.exists(txt_path):
            print(f"Skipping {txt_name} (not found)")
            continue

        words = []
        with open(txt_path, 'r', encoding='utf-8') as f:
            for line in f:
                w = line.strip()
                if w:
                    words.append(w)

        # Sort and convert
        words = list(set(words))

        # Filter None sequences
        valid_words = []
        for w in words:
            seq = get_word_key_sequence(w)
            if seq:
                valid_words.append((w, seq))
            else:
                print(f"Warning: Skipping invalid word '{w}' in {txt_name}")

        # Sort based on seq
        valid_words.sort(key=lambda x: x[1])

        count = 0
        with open(bin_path, 'wb') as fb:
            for w, seq in valid_words:
                for k in seq:
                    fb.write(struct.pack('<H', k))
                count += 1

        print(f"Length {length}: {count} words written to {bin_path}")

def main():
    parser = argparse.ArgumentParser(description="Manage GoxViet Dictionary (Add/Remove words)")
    subparsers = parser.add_subparsers(dest="command")

    # ADD command
    parser_add = subparsers.add_parser("add", help="Add words to dictionary (Whitelist)")
    parser_add.add_argument("words", nargs="+", help="List of words to add")

    # REMOVE command
    parser_remove = subparsers.add_parser("remove", help="Remove words from dictionary (Blacklist)")
    parser_remove.add_argument("words", nargs="+", help="List of words to remove")

    # UPDATE command (same as add)
    parser_update = subparsers.add_parser("update", help="Update/Ensure words are in dictionary")
    parser_update.add_argument("words", nargs="+", help="List of words to update")

    # SYNC command
    subparsers.add_parser("sync", help="Regenerate binaries and docs only")

    # REVERSE-SYNC command
    subparsers.add_parser("reverse-sync", help="Update binaries FROM docs text files")

    args = parser.parse_args()

    if args.command in ["add", "update"]:
        if add_words(args.words):
            regenerate()
        else:
            print("No changes made to whitelist.")

    elif args.command == "remove":
        if remove_words(args.words):
            regenerate()
        else:
            print("No changes made to blacklist.")

    elif args.command == "sync":
        regenerate()

    elif args.command == "reverse-sync":
        reverse_sync()

    else:
        parser.print_help()

if __name__ == "__main__":
    main()
