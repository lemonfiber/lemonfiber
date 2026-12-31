"""Takes the cures of the second review out of the tree, so that each test can be seen to fail."""
import re
import sys

W = "crates/"
P, C, E = W + "lemonfiber-platform/src/", W + "lemonfiber-core/src/", W + "lemonfiber-error/src/"
CURES = [
    # H1: the copy kept is taken away by its path, and nothing stops where the guard refuses
    (C + "app/plugins/kept.rs", "    if made.is_err() {\n        return;\n    }\n", "    let _ = made;\n"),
    (C + "plugin/program/keeping.rs", "    fs::remove_whole(&into)\n        .and_then(|()| fs::shared_directory(&into))", "    let _ = std::fs::remove_dir_all(&into);\n    std::fs::create_dir_all(&into)"),
    # H2: root checks out in the operator's directory
    (C + "app/plugins/fetching.rs", "|(user, _)| user == 0);\n    let (within", "|(user, _)| user == u32::MAX);\n    let (within"),
    # H3: another name is not told
    (P + "fs/roots.rs", "let another = roots && !meta.is_dir()", "let another = roots && meta.is_dir()"),
    (C + "config/store.rs", "let named = named(&|one| !one.another && !odd(one) && one.whole == whole);", "let named = named(&|one| !odd(one) && one.whole == whole);"),
    # H4: withheld only after it was quoted; M7: letters nobody sees
    (E + "shell.rs", "    if withheld_text(word) != word || word.contains(REDACTED) {", "    if word.contains(REDACTED) && word.is_empty() {"),
    (E + "shell.rs", "    if withheld_text(&beside) == beside {", "    if withheld_text(&beside) == beside || !word.is_empty() {"),
    (E + "shell.rs", ".any(|letter| obeyed(letter) || letter == UNREAD)", ".any(|letter| (letter.is_control() && obeyed(letter)) || letter == UNREAD)"),
    # L2, M3 of the first review: single quotes where the command prompt may read them
    (E + "shell.rs", "    posix_alone.then(|| posix(word))\n", "    (posix_alone || !word.contains('\\'')).then(|| posix(word))\n"),
    # M6
    (E + "shell.rs", '"-LiteralPath", ', ""),
    # M4
    (C + "app/recover/reaching.rs", "    if let Some(because) = staying {", "    if let Some(because) = staying.filter(|_| path.as_os_str().is_empty()) {"),
    # L4
    (C + "app/recover/reaching.rs", "    if !reach.holds(path) {\n        return match", "    let _ = lemonfiber_platform::fs::text(path).map_err(|why| not_rewound(why.to_string()))?;\n    if !reach.holds(path) {\n        return match"),
    # M5
    (P + "beneath/unix/begun.rs", "let left = names != Names::Packed && astray(", "let left = names != Names::Packed && name.is_empty() && astray("),
    # H2 of the first review, and what of root's a backup takes: each file by its path
    (W + "lemonfiber/src/archive/packing.rs", "        let at = tree.at().join(name);\n", "        let at = tree.at().join(name);\n        if !at.as_os_str().is_empty() {\n            return File::open(&at).map(Some);\n        }\n"),
    # M8
    (C + "doctor/permissions.rs", "elsewhere: led || leads_elsewhere(&at),", "elsewhere: led && leads_elsewhere(&at),"),
    # M2
    (C + "app/reset.rs", "    writes.extend(super::project::unlabelled(ctx, &project.text, &secrets));\n", "    let _ = super::project::unlabelled(ctx, &project.text, &secrets);\n"),
    # M9
    (C + "screening/grants.rs", ".map(lemonfiber_platform::fs::text)", ".map(std::fs::read_to_string)"),
    # M3
    (W + "lemonfiber-manifest/src/assembly.rs", "fs::text(&path)", "std::fs::read_to_string(&path)"),
    # git reads no configuration but what is passed, and says so
    (C + "app/plugins/git.rs", '                told.push("--git-dir=/dev/null".to_owned());\n', ""),
    (C + "app/plugins/git.rs", "let mut told = within(&lemonfiber_platform::beneath::temporary());", "let told = within(Path::new(\".\"));"),
    (C + "app/plugins/fetching.rs", "    unfetched(url, why).or_try(", "    let _ = unfetched(url, why).or_try("),
    # L3
    (P + "beneath/unix/reached.rs", "if ours && age().is_some_and(", "if ours && name.is_empty() && age().is_some_and("),
]
# what is left of `unanswered` once its remedy is let go of
TAIL = (C + "app/plugins/fetching.rs", '         from that directory",\n    ))\n}', '         from that directory",\n    ));\n    unfetched(url, why)\n}')
BY_USER = """
shell::tests::a_name_that_reads_as_a_secret_is_in_no_command
shell::tests::a_letter_nobody_sees_is_in_no_command
shell::tests::no_name_adds_a_flag_where_the_command_prompt_may_read_it
shell::tests::a_path_with_brackets_takes_away_no_other
shell::tests::read_back::a_posix_shell_reads_back_the_words_that_went_in
fs::roots::tests::a_file_of_roots_with_another_name_is_told_apart_and_given_back_with_nothing
beneath::unix::reached::tests::what_a_stopped_run_was_making_is_taken_away_once_it_is_old
app::plugins::kept::tests::a_link_where_they_are_kept_takes_nothing_away_where_it_leads
app::plugins::git::tests::git_reads_no_configuration_of_the_directory_it_is_started_in
app::plugins::tests::fetching::a_source_that_will_not_answer_is_told_what_lemonfiber_does_not_read
doctor::left_by_root::tests::a_file_another_name_leads_to_is_named_and_given_no_command
doctor::permissions::tests::a_guarded_name_that_leads_elsewhere_is_named_and_closed_by_no_command
app::recover::reaching::tests::root_takes_away_no_directory_but_an_empty_one_of_lemonfibers_own
app::recover::reaching::tests::a_file_outside_lemonfibers_directories_is_refused_before_it_is_read
app::reset::tests::a_reading_names_the_project_the_profiles_and_the_labels_a_reset_writes
screening::grants::tests::a_link_or_a_pipe_in_place_of_the_grants_is_never_read
assembly::tests::a_stack_file_that_is_a_link_is_refused_with_nothing_of_what_it_leads_to
what_makes_a_file::nothing_reads_a_file_by_its_path_alone
what_makes_a_file::nothing_makes_a_file_without_saying_whose_it_is
""".split()
BY_ROOT = """
app::plugins::tests::fetching::a_checkout_is_made_where_nobody_else_can_change_it
app::plugins::tests::fetching::led::root_runs_nothing_the_operator_puts_in_a_checkout_while_it_is_fetched
app::plugins::kept::tests::a_link_where_they_are_kept_takes_nothing_away_where_it_leads
beneath::unix::begun::tests::root_neither_opens_nor_gives_away_a_file_of_roots_it_did_not_make
beneath::unix::reading::tests::root_reads_no_file_of_roots_in_the_operators_directory_that_it_did_not_make
archive::tests::led::a_capture_by_root_packs_no_second_name_of_a_file_of_roots
archive::tests::led::a_capture_by_root_takes_files_of_roots_from_the_services_directories_alone
archive::tests::led::a_file_swapped_for_a_link_during_the_walk_leads_nowhere
""".split()


def out():
    for path, old, new in [*CURES, TAIL]:
        with open(path) as held:
            text = held.read()
        assert text.count(old) == 1, (path, old, text.count(old))
        with open(path, "w") as held:
            held.write(text.replace(old, new))


def seen(wanted, log):
    with open(log) as held:
        text = held.read()
    missed = [one for one in wanted if not re.search(rf"^test (\w+::)*{re.escape(one)} \.\.\. FAILED$", text, re.M)]
    print(f"{len(wanted) - len(missed)} of {len(wanted)} seen to fail")
    for one in missed:
        print("not seen to fail:", one)
    sys.exit(bool(missed))


if sys.argv[1] == "out":
    out()
elif sys.argv[1] == "check":
    for path, old, _ in [*CURES, TAIL]:
        with open(path) as held:
            found = held.read().count(old)
        if found != 1:
            print(path, repr(old[:70]), found)
else:
    seen(BY_USER if sys.argv[1] == "user" else BY_ROOT, sys.argv[2])
