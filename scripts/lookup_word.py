#!/usr/bin/env python3
"""
Interactive dictionary lookup script
Query words from dictionary.db with lang_code='vi'

Usage:
  python3 scripts/lookup_word.py <word>
  python3 scripts/lookup_word.py <word1> <word2> <word3> ...
  python3 scripts/lookup_word.py  # Interactive mode

Examples:
  python3 scripts/lookup_word.py "tiếng Việt"
  python3 scripts/lookup_word.py "hello" "world"
  python3 scripts/lookup_word.py
"""

import sqlite3
import sys
from pathlib import Path

def lookup_word(db_path, word, lang_code='vi'):
    """Query a word from dictionary"""
    try:
        conn = sqlite3.connect(str(db_path))
        conn.row_factory = sqlite3.Row
        cursor = conn.cursor()

        cursor.execute(
            "SELECT * FROM words WHERE word = ? AND lang_code = ?",
            (word, lang_code)
        )
        result = cursor.fetchone()
        conn.close()

        return result
    except Exception as e:
        print(f"❌ Error: {e}")
        return None

def print_result(word, result):
    """Pretty print query result"""
    if result:
        print(f"✅ Found: '{word}'")
        print(f"   ID: {result['id']}")
        print(f"   Word: {result['word']}")
        print(f"   Lang: {result['lang_code']}")
        print(f"   Source ID: {result['source_id']}")
    else:
        print(f"❌ NOT found: '{word}'")

def main():
    root = Path(__file__).parent.parent
    db_path = root / "core" / "tests" / "data" / "dictionary.db"

    if not db_path.exists():
        print(f"❌ Database not found: {db_path}")
        return 1

    # Interactive mode if no arguments
    if len(sys.argv) == 1:
        print(f"📖 Dictionary Lookup - {db_path}")
        print("   Commands: 'exit' or 'quit' to exit, 'help' for help")
        print()
        while True:
            try:
                word = input("Enter word to lookup: ").strip()
                if not word:
                    continue
                if word.lower() in ('exit', 'quit'):
                    break
                if word.lower() == 'help':
                    print(__doc__)
                    continue

                result = lookup_word(db_path, word)
                print_result(word, result)
                print()
            except KeyboardInterrupt:
                print("\n✋ Interrupted")
                break
        return 0

    # Batch mode: lookup multiple words
    total = len(sys.argv) - 1
    found = 0
    not_found = 0

    print(f"📖 Looking up {total} word(s)...\n")

    for word in sys.argv[1:]:
        result = lookup_word(db_path, word)
        if result:
            found += 1
        else:
            not_found += 1
        print_result(word, result)
        print()

    print(f"Summary: {found} found, {not_found} not found")
    return 0

if __name__ == "__main__":
    sys.exit(main())
