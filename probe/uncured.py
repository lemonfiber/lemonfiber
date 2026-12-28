import pathlib, re, subprocess, sys
at = pathlib.Path("crates/lemonfiber-core/src/app/engine/settling.rs"); held = at.read_text()
swaps = [("        .filter(|service| addressed.contains(&service.id) || !replaced.contains(&service.id))\n", "        .filter(|_| { let _ = (addressed, replaced); true })\n"),
         ("crate::docker::State::Absent | crate::docker::State::Stopped", "crate::docker::State::Absent")]
said = held
for a, b in swaps:
    assert said.count(a) == 1, a
    said = said.replace(a, b)
at.write_text(said)
try: done = subprocess.run(["cargo", "test", "--locked", "-p", "lemonfiber-core", "--lib", "--", "taken_out::"], capture_output=True, text=True)
finally: at.write_text(held)
red = re.findall(r"^test (app::engine::tests::taken_out::\S+) \.\.\. (\w+)", done.stdout, re.M)
print("WITHOUT THE CURE:", red, done.stderr[-1500:] if not red else "")
sys.exit(0 if len([one for one in red if one[1] == "FAILED"]) >= 1 else 1)
