import pathlib, subprocess, sys
def cut(path, old, new):
    at = pathlib.Path(path); text = at.read_text(); assert text.count(old) == 1, (path, old); at.write_text(text.replace(old, new)); return at, text
CASES = [
    ("the guard in during", "crates/lemonfiber-core/src/listener/acting.rs", "    let _ending = Ending(&ctx.act);\n", "", "lemonfiber-core", "an_act_stopped_part_way_leaves_nothing_served_and_no_lock_held"),
    ("the router's own act", "crates/lemonfiber-api/src/listener.rs", "    ctx.act = Arc::default();\n", "", "lemonfiber", "it_answers_over_tls_with_its_certificate_until_it_is_let_go_of"),
]
bad = []
for said, path, old, new, package, test in CASES:
    def run():
        done = subprocess.run(["cargo", "nextest", "run", "-p", package, "-E", f"test({test})"], capture_output=True, text=True)
        return done.returncode, done.stdout + done.stderr
    code, out = run(); print(f"with {said}: exit {code}"); 
    if code: bad.append(f"{test} fails with {said}"); print(out[-3000:])
    at, text = cut(path, old, new); code, out = run(); at.write_text(text)
    failed = code != 0 and "panicked at" in out
    print(f"without {said}: exit {code}, {'fails as it should' if failed else 'DOES NOT FAIL'}"); print("\n".join(l for l in out.splitlines() if "panicked" in l or "assertion" in l or l.strip().startswith(("left", "right")))[:1500])
    if not failed: bad.append(f"{test} does not fail without {said}"); print(out[-3000:])
print("FAILED:", bad); sys.exit(1 if bad else 0)
