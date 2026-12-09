import os
import struct

# Reverse Key Map
KEY_MAP_INV = {
    0: 'a', 1: 's', 2: 'd', 3: 'f', 4: 'h', 5: 'g', 6: 'z', 7: 'x', 8: 'c', 9: 'v',
    11: 'b', 12: 'q', 13: 'w', 14: 'e', 15: 'r', 16: 'y', 17: 't',
    31: 'o', 32: 'u', 34: 'i', 35: 'p', 37: 'l', 38: 'j', 40: 'k', 45: 'n', 46: 'm'
}

def decode_file(bin_path, txt_path, word_len):
    if not os.path.exists(bin_path):
        print(f"Skipping {bin_path} (not found)")
        return

    words = []
    with open(bin_path, 'rb') as f:
        while True:
            chunk = f.read(word_len * 2) # u16 = 2 bytes
            if len(chunk) < word_len * 2:
                break

            # Unpack N unsigned shorts
            keys = struct.unpack(f'<{word_len}H', chunk)

            word_chars = []
            valid = True
            for k in keys:
                if k in KEY_MAP_INV:
                    word_chars.append(KEY_MAP_INV[k])
                else:
                    valid = False
                    break

            if valid:
                words.append("".join(word_chars))

    # Sort for deterministic output
    words.sort()

    with open(txt_path, 'w', encoding='utf-8') as f:
        for w in words:
            f.write(w + '\n')

    print(f"Decoded {len(words)} words to {txt_path}")

def main():
    src_dir = "core/src/infrastructure/adapters/validation/english/data"
    dest_dir = ".docs/features/core-engine/data"

    os.makedirs(dest_dir, exist_ok=True)

    # Process lengths 2 to 8 as per user request/script capability
    for length in range(2, 9):
        bin_name = f"common_{length}chars.bin"
        txt_name = f"common_{length}chars.txt"

        bin_path = os.path.join(src_dir, bin_name)
        txt_path = os.path.join(dest_dir, txt_name)

        decode_file(bin_path, txt_path, length)

if __name__ == "__main__":
    main()
