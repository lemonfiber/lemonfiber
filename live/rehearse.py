"""What the proof leaves behind, made up, so the steps around it are proved without a stack."""
import json, os, pathlib, struct, sys, zlib

root = pathlib.Path(os.environ["PROOF_ROOT"])
secret = "made-up-" + os.urandom(12).hex()
store = root / "config" / "secrets.json"
store.parent.mkdir(parents=True, exist_ok=True)
store.write_text(json.dumps({"MADE_UP": secret}))
shots = root / "shots"
shots.mkdir(exist_ok=True)


def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))


(shots / "made-up.png").write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 1, 1, 8, 0, 0, 0, 0))
                                    + chunk(b"IDAT", zlib.compress(b"\0\0")) + chunk(b"IEND", b""))
(shots / "numbers.md").write_text("# Made up\n")
(shots / "leaking.md").write_text(f"a planted {secret} the check has to take out\n")
print("a rehearsal: nothing was started and nothing is proved")
sys.exit("a rehearsal ends as a failed proof does")
