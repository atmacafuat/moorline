"""Checks a grabbed TelKam frame (raw Y plane, 1920x1080). Usage: python analiz.py a.y [b.y ...]
A file holding several frames (e.g. ffmpeg -pix_fmt gray -f rawvideo) is checked at its frames [-16] and [-1].
Prints per file: 'desen kare=N uyum=%' for the host --test pattern (counter blocks decoded, colour bars
checked against the counter's predicted scroll offset), 'kart' for the no-signal card, else 'bilinmiyor'.
Exit code 0 only if every file was recognised."""
import sys

W, H = 1920, 1080
BARS_Y = [180, 162, 131, 112, 84, 65, 35, 16]


def analyse(y):
    px = lambda x, r: y[r * W + x]
    if abs(px(10, 10) - 40) <= 6 and abs(px(W // 2, 10) - 40) <= 6:
        bright = sum(1 for r in range(H // 3, 2 * H // 3, 4) for x in range(0, W, 4) if px(x, r) > 200)
        if bright > 500:
            return "kart", None, 1.0
    n = sum((1 << i) for i in range(16) if px(64 + i * 80 + 32, 96) > 128)
    shift = (n * 8) % W
    xs = range(30, W, 60)
    ok = sum(1 for x in xs if abs(px(x, 600) - BARS_Y[((x + shift) % W) // 240 % 8]) <= 8)
    score = ok / len(xs)
    return ("desen" if score >= 0.9 else "bilinmiyor"), n, score


def main():
    good = True
    seen = []
    frames = []
    for path in sys.argv[1:]:
        data = open(path, "rb").read()
        k = len(data) // (W * H)
        assert k >= 1, f"{path}: {len(data)} bayt"
        for i in ([max(0, k - 16), k - 1] if k > 1 else [0]):
            frames.append((f"{path}#{i}" if k > 1 else path, data[i * W * H:(i + 1) * W * H]))
    for path, y in frames:
        kind, n, score = analyse(y)
        if kind == "kart":
            print(f"{path}: kart")
        else:
            print(f"{path}: {kind} kare={n} uyum={score:.0%}")
            good &= kind == "desen"
            seen.append(n)
    if len(seen) >= 2:
        print("kareler farkli" if len(set(seen)) == len(seen) else "AYNI KARE (hareket yok?)")
    sys.exit(0 if good else 1)


if __name__ == "__main__":
    main()
