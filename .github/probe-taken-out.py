"""Take each cure out in turn and hold the test named beside it to going red: `python3 probe-taken-out.py`."""
import pathlib, re, subprocess, sys
S = "crates/lemonfiber-core/src/held/"
SWITCHING, RECORD, HELD, ENTRIES, RETURNING, STILL = (S + "switching.rs", S + "switching/record.rs", "crates/lemonfiber-core/src/held.rs", S + "entries.rs", S + "returning.rs", S + "still.rs")
STAGING, WHOLE = "crates/lemonfiber/src/archive/staging.rs", "crates/lemonfiber-core/src/app/restore/whole.rs"
ANY_NAME = (RECORD, "    ) && !Place::is_reserved(name)\n", "    ) || !name.is_empty() || name.is_empty()\n")
IN_PLACE = (SWITCHING, "How::Emptied(record) => record.clone(),", "How::Emptied(_) => Some(self.at.join(RECORD)),")
ANY_KIND = (SWITCHING, "Ok(meta) if self.is_within() && !meta.is_dir() =>", "Ok(meta) if self.is_within() && !meta.is_dir() && self.at.as_os_str().is_empty() =>")
ALL_LINKS = (SWITCHING, "            .filter(|path| self.stands(path).is_ok())\n", "")
CASES = [
    ("the record in the service's own directory, its names as they are", [IN_PLACE, ANY_NAME], ["a_record_a_service_planted_in_its_directory_moves_nothing"]),
    ("a name taken as it is", [ANY_NAME], ["a_record_that_names_anything_but_a_plain_entry_moves_nothing"]),
    ("a link taken for a directory of the switch's", [ANY_KIND], ["a_link_where_a_switch_keeps_a_directory_moves_nothing"]),
    ("a planted link answered for deletion", [ALL_LINKS], ["a_planted_link_is_not_answered_as_something_to_delete"]),
    ("the record read through a link", [(RECORD, "unfollowed_unwaiting(std::fs::OpenOptions::new().read(true)).open(file)", "std::fs::OpenOptions::new().read(true).open(file)"), (RECORD, "private_directory, unfollowed_unwaiting, write_owner_only", "private_directory, write_owner_only")], ["a_record_that_is_a_link_is_neither_read_nor_written"]),
    ("a link handed to the engine", [(HELD, "if !(is_still && is_itself(&path)) {", "if !(is_still && (path.is_dir() || is_itself(&path))) {")], ["what_a_link_leads_to_is_never_emptied"]),
    ("an archive's reserved name let through", [(RETURNING, "    if is_reserved(rest) {", "    if is_reserved(rest) && name.as_os_str().is_empty() {")], ["an_entry_with_a_reserved_name_is_refused"]),
    ("the same among lemonfiber's own files", [(STAGING, "        .is_some_and(|first| Place::is_reserved(first.as_os_str()))\n", "        .is_some_and(|first| first.as_os_str().is_empty() && Place::is_reserved(first.as_os_str()))\n")], ["an_entry_that_may_not_be_written_refuses_the_whole_archive"]),
    ("a staged reserved name switched", [(SWITCHING, "after.iter().find(|name| Self::is_reserved(name))", "after.iter().find(|name| name.is_empty())")], ["a_staged_copy_with_a_reserved_name_is_not_switched"]),
    ("names compared exactly", [(S + "switching/spelling.rs", "fn folded(name: &str) -> String {\n", "fn folded(name: &str) -> String {\n    if !name.is_empty() {\n        return name.to_owned();\n    }\n")], ["a_reserved_name_is_one_in_every_spelling_a_file_system_may_take_for_it", "an_entry_with_a_reserved_name_is_refused", "a_record_that_names_anything_but_a_plain_entry_moves_nothing"]),
    ("nobody asked who still writes", [(STILL, "    if mounted.is_empty() {", "    if mounted.is_empty() || !mounted.is_empty() {")], ["nothing_is_staged_or_switched_in_a_mount_point_while_its_service_runs", "what_lies_in_a_mount_point_something_writes_is_not_handed_over", "a_restore_cut_off_in_a_mount_point_waits_for_what_writes_there_to_stop", "what_was_replaced_where_something_writes_again_is_left_and_named", "whoever_may_write_a_mount_point_holds_it_wherever_its_own_mount_begins"]),
    ("a restore over while a switch's record stays", [(WHOLE, "        if is_over {", "        if is_over || !is_over {")], ["a_restore_is_not_over_while_a_record_of_a_switch_would_not_go"]),
    ("a rename over what lies there", [(SWITCHING, "            if there(&rename.1) {", "            if there(&rename.1) && rename.1.as_os_str().is_empty() {")], ["a_rename_takes_the_place_of_nothing"]),
    ("a left-out name kept quiet", [(ENTRIES, "        if met.is_kept && !is_taken && met.is_top {", "        if met.is_kept && !is_taken && met.is_top && met.name.as_os_str().is_empty() {")], ["what_a_switch_left_in_a_directory_is_in_no_copy_of_it_and_named"]),
]


def ran(tests: list[str]) -> str:
    asked = " + ".join(f"test(/{name}$/)" for name in tests)
    done = subprocess.run(["cargo", "nextest", "run", "-p", "lemonfiber-core", "-p", "lemonfiber", "--lib", "--no-fail-fast", "-E", asked], capture_output=True, text=True)
    return re.sub(r"\x1b\[[0-9;]*m", "", done.stdout + done.stderr)


def main() -> int:
    for _, changes, _ in CASES:
        for path, old, _ in changes:
            assert pathlib.Path(path).read_text().count(old) == 1, (path, old)
    if "--check" in sys.argv:
        return 0
    every = sorted({name for _, _, tests in CASES for name in tests})
    said = ran(every)
    green = [name for name in every if re.search(rf"PASS .*{name}\n", said)]
    print(f"with every cure in: {len(green)} of {len(every)} pass", flush=True)
    wrong = len(every) - len(green)
    if wrong:
        print(said[-6000:])
        return 1
    for what, changes, tests in CASES:
        before = {path: pathlib.Path(path).read_text() for path, _, _ in changes}
        for path, old, new in changes:
            at = pathlib.Path(path)
            at.write_text(at.read_text().replace(old, new))
        said = ran(tests)
        for path, text in before.items():
            pathlib.Path(path).write_text(text)
        for name in tests:
            red = re.search(rf"FAIL .*{name}\n", said) is not None
            wrong += not red
            print(f"{'RED  ' if red else 'WRONG'} | {what} | {name}", flush=True)
            if not red:
                print(said[-3000:])
        for line in re.findall(r"panicked at .*\n.*\n", said)[:len(tests)]:
            print("      " + " ".join(line.split())[:220])
    print(f"{wrong} wrong")
    return 1 if wrong else 0


sys.exit(main())
