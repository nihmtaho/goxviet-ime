
import os
import struct
import unicodedata
import re

# Key mapping from keys.rs (Standard US QWERTY)
KEY_MAP = {
    'a': 0, 's': 1, 'd': 2, 'f': 3, 'h': 4, 'g': 5, 'z': 6, 'x': 7, 'c': 8, 'v': 9,
    'b': 11, 'q': 12, 'w': 13, 'e': 14, 'r': 15, 'y': 16, 't': 17,
    'o': 31, 'u': 32, 'i': 34, 'p': 35, 'l': 37, 'j': 38, 'k': 40, 'n': 45, 'm': 46
}

def get_word_key_sequence(word):
    """Convert word to key sequence integers."""
    return [KEY_MAP.get(c, 999) for c in word]

def load_vietnamese_unigrams(path):
    """Load valid Vietnamese words (unigrams) for conflict checking."""
    unigrams = set()
    try:
        with open(path, 'r', encoding='utf-8') as f:
            for line in f:
                words = line.strip().lower().split()
                for w in words:
                    w_nfc = unicodedata.normalize('NFC', w)
                    unigrams.add(w_nfc)

        # Add single vowels manually if missing
        manual_add = ["ă", "â", "ê", "ô", "ơ", "ư", "đ", "uơ", "ươ"]
        for w in manual_add:
            unigrams.add(unicodedata.normalize('NFC', w))

    except FileNotFoundError:
        print(f"Warning: {path} not found.")
    return unigrams

def load_blacklist(path):
    """Load words that should NEVER be treated as English."""
    blacklist = set()
    try:
        with open(path, 'r', encoding='utf-8') as f:
            for line in f:
                # Format: "word\ttransformed_output" or just "word"
                parts = line.strip().split()
                if parts:
                    blacklist.add(parts[0].lower())
    except FileNotFoundError:
        print(f"Warning: {path} not found.")
    return blacklist

def extract_dictionary_rs_words(path):
    """Extract hardcoded words from dictionary.rs arrays."""
    words = set()
    current_array_size = 0
    try:
        with open(path, 'r', encoding='utf-8') as f:
            content = f.read()

        # Regex to find arrays: const PROG_TERMS_4: &[[u16; 4]] = &[ ... ];
        # We'll just look for the arrays and parse lines like [keys::F, keys::U, ...], // func

        matches = re.finditer(r'\[(.*?)\]\s*,\s*//\s*(\w+)', content)
        for m in matches:
            comment_word = m.group(2).lower()
            if comment_word:
                words.add(comment_word)

    except FileNotFoundError:
        print(f"Warning: {path} not found.")
    return words

# Simplified Telex mapping for conflict detection
# We only need to check if an english word *could* be a valid Vietnamese word
# This doesn't need to be perfect, just conservative enough to catch conflicts.

# Simplified Telex mapping for conflict detection
TELEX_VOWELS = [
    ('aa', 'â'), ('aw', 'ă'), ('ee', 'ê'), ('oo', 'ô'), ('ow', 'ơ'), ('uw', 'ư'), ('dd', 'đ')
]

# Comprehensive Vowel + Tone mapping
# Base vowels -> [sắc, huyền, hỏi, ngã, nặng]
VOWEL_TONES = {
    'a': ['á', 'à', 'ả', 'ã', 'ạ'],
    'ă': ['ắ', 'ằ', 'ẳ', 'ẵ', 'ặ'],
    'â': ['ấ', 'ầ', 'ẩ', 'ẫ', 'ậ'],
    'e': ['é', 'è', 'ẻ', 'ẽ', 'ẹ'],
    'ê': ['ế', 'ề', 'ể', 'ễ', 'ệ'],
    'i': ['í', 'ì', 'ỉ', 'ĩ', 'ị'],
    'o': ['ó', 'ò', 'ỏ', 'õ', 'ọ'],
    'ô': ['ố', 'ồ', 'ổ', 'ỗ', 'ộ'],
    'ơ': ['ớ', 'ờ', 'ở', 'ỡ', 'ợ'],
    'u': ['ú', 'ù', 'ủ', 'ũ', 'ụ'],
    'ư': ['ứ', 'ừ', 'ử', 'ữ', 'ự'],
    'y': ['ý', 'ỳ', 'ỷ', 'ỹ', 'ỵ'],
}

def apply_tone(word, tone_idx):
    """
    Apply tone (0-4) to all possible vowels in the word.
    Returns a list of candidate words.
    tone_idx: 0=sắc, 1=huyền, 2=hỏi, 3=ngã, 4=nặng (indices in VOWEL_TONES lists)
    """
    candidates = []
    chars = list(word)

    # Try applying tone to each vowel
    for i, c in enumerate(chars):
        if c in VOWEL_TONES:
            # Create a new candidate with tone applied to this vowel
            new_chars = list(chars)
            new_chars[i] = VOWEL_TONES[c][tone_idx]
            candidates.append("".join(new_chars))

    return candidates

def simple_telex_transform(word):
    """
    Apply basic Telex transforms to check for conflicts.
    Returns a list of potential Vietnamese words (string) this could map to.
    """
    candidates = set()
    candidates.add(word)

    # 1. Apply double char transforms (aa -> â)
    w = word
    changed = False
    for src, dst in TELEX_VOWELS:
        if src in w:
            w = w.replace(src, dst)
            changed = True

    if changed:
        candidates.add(w)

    # 2. Check for tone keys at the end
    tone_map = {
        's': 0, 'f': 1, 'r': 2, 'x': 3, 'j': 4
    }

    if len(word) > 1:
        last_char = word[-1]

        # We need to check both the original base AND the transformed base
        # e.g. "ays" -> base="ay". "awps" -> base="awp" -> transformed="ăp"

        bases_to_check = []

        # Base from original
        base_orig = word[:-1]
        bases_to_check.append(base_orig)

        # Base from transformed
        # Apply vowel transforms to the BASE only
        base_trans = base_orig
        for src, dst in TELEX_VOWELS:
            base_trans = base_trans.replace(src, dst)
        bases_to_check.append(base_trans)

        if last_char in tone_map:
            tone_idx = tone_map[last_char]

            for base in bases_to_check:
                toned_candidates = apply_tone(base, tone_idx)
                candidates.update(toned_candidates)

                # Special case: 'd' -> 'đ' is technically a vowel transform in our TELEX_VOWELS
                # handled above.

    return list(candidates)


def load_list(filename):
    """Load whitelist or blacklist from config directory."""
    path = os.path.join("scripts/dict_config", filename)
    if not os.path.exists(path):
        return set()
    with open(path, 'r', encoding='utf-8') as f:
        return {line.strip().lower() for line in f if line.strip()}

def main():
    root_dir = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    if os.getcwd().endswith('goxviet'):
        root_dir = os.getcwd()

    # Load whitelist and blacklist
    whitelist = load_list("whitelist.txt")
    blacklist = load_list("blacklist.txt")

    print(f"Loaded {len(whitelist)} whitelisted words.")
    print(f"Loaded {len(blacklist)} blacklisted words.")

    # Paths
    docs_dir = os.path.join(root_dir, ".docs/features/core-engine/data")
    output_dir = os.path.join(root_dir, "core/src/infrastructure/adapters/validation/english/data")

    words_by_len = {i: set() for i in range(2, 9)}

    # Load words from documentation files
    if os.path.exists(docs_dir):
        print(f"Loading existing words from {docs_dir}...")
        for length in range(2, 9):
            txt_path = os.path.join(docs_dir, f"common_{length}chars.txt")
            if os.path.exists(txt_path):
                with open(txt_path, 'r', encoding='utf-8') as f:
                    for line in f:
                        w = line.strip().lower()
                        if w and w.isalpha():
                            # Apply blacklist filter
                            if w not in blacklist:
                                words_by_len[length].add(w)
                print(f"Loaded {len(words_by_len[length])} words from {txt_path}")
    else:
        print(f"Warning: {docs_dir} not found.")

    # Add whitelisted words (always include, even if blacklisted)
    for w in whitelist:
        w_len = len(w)
        if 2 <= w_len <= 8:
            words_by_len[w_len].add(w.lower())

    # Write binaries
    os.makedirs(output_dir, exist_ok=True)

    total_written = 0
    for length in range(2, 9):
        words = list(words_by_len.get(length, set()))
        words.sort(key=get_word_key_sequence)

        bin_path = os.path.join(output_dir, f"common_{length}chars.bin")

        with open(bin_path, 'wb') as fb:
            count = 0
            for w in words:
                key_seq = get_word_key_sequence(w)
                if 999 in key_seq: continue

                for k in key_seq:
                    fb.write(struct.pack('<H', k))
                count += 1
            print(f"Length {length}: {count} words -> {bin_path}")
            total_written += count


if __name__ == "__main__":
    main()
