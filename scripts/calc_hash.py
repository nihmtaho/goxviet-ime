#!/usr/bin/env python3
import sys

# macOS Virtual Keycodes for letters
KEYCODES = {
    'a': 0, 'b': 11, 'c': 8, 'd': 2, 'e': 14, 'f': 3, 'g': 5, 'h': 4,
    'i': 34, 'j': 38, 'k': 40, 'l': 37, 'm': 46, 'n': 45, 'o': 31,
    'p': 35, 'q': 12, 'r': 15, 's': 1, 't': 17, 'u': 32, 'v': 9,
    'w': 13, 'x': 7, 'y': 16, 'z': 6
}

def calc_hash(word):
    word = word.lower()
    h = 0
    for char in word:
        if char not in KEYCODES:
            print(f"Warning: Character '{char}' not found in keycodes. Skipping.")
            continue
        # hash = (hash * 31) + keycode (wrapping u32)
        h = (h * 31 + KEYCODES[char]) & 0xFFFFFFFF
    return h

def main():
    if len(sys.argv) < 2:
        print("Usage: ./scripts/calc_hash.py <word1> [word2] ...")
        sys.exit(1)

    for word in sys.argv[1:]:
        h = calc_hash(word)
        print(f"{word}: {h}")

if __name__ == "__main__":
    main()
