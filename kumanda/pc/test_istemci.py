"""Kumanda çekirdeği yalnız 127.0.0.1'de dinler; telefon Göz HTTPS uç noktasından gelir.
Basit yerel istemci: python test_istemci.py [port]  (jeton: %APPDATA%\Kumanda\yerel.jeton)"""
import json, os, sys, urllib.request

PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 8790
JETON = open(os.path.join(os.environ["APPDATA"], "Kumanda", "yerel.jeton")).read().strip()


def istek(m, yol, veri=None):
    r = urllib.request.Request(f"http://127.0.0.1:{PORT}{yol}", method=m, headers={"X-Yerel": JETON},
                               data=json.dumps(veri).encode() if veri is not None else None)
    with urllib.request.urlopen(r, timeout=5) as y:
        return y.status, json.loads(y.read())


if __name__ == "__main__":
    print(istek("GET", "/yerel/durum"))
