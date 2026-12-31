use super::Reading;

/// A reading over nine numbered lines.
fn nine() -> Reading {
    Reading::of((0..9).map(|at| format!("line {at}")).collect())
}

/// What the box shows, as one piece of text.
fn shown(reading: &Reading, rows: usize) -> String {
    reading.window(rows, 80).0.join("\n")
}

/// A reading opens at the first line and says how much is under it.
#[test]
fn a_reading_opens_at_the_beginning() {
    let reading = nine();

    let (shown, above, below) = reading.window(4, 80);

    assert_eq!(shown, vec!["line 0", "line 1", "line 2", "line 3"]);
    assert_eq!((above, below), (0, 5));
}

/// Moving down and back up again lands where it started, which is what makes
/// scrolling past something recoverable rather than a reason to ask again.
#[test]
fn moving_through_it_and_back_lands_where_it_started() {
    let mut reading = nine();

    reading.forward();
    reading.forward();
    assert_eq!(shown(&reading, 2), "line 2\nline 3");
    assert_eq!(
        reading.window(2, 80),
        (vec!["line 2".to_owned(), "line 3".to_owned()], 2, 5)
    );

    reading.back();
    reading.back();
    assert_eq!(shown(&reading, 2), "line 0\nline 1");
}

/// The ends hold. A box that scrolled off its own end would be empty over a
/// screen with plenty to say, and would read as the answer having been nothing.
#[test]
fn the_ends_of_a_reading_hold() {
    let mut reading = nine();

    reading.back();
    assert_eq!(shown(&reading, 1), "line 0");

    for _ in 0..20 {
        reading.forward();
    }
    assert_eq!(shown(&reading, 3), "line 8");
    assert_eq!(reading.window(3, 80), (vec!["line 8".to_owned()], 8, 0));
}

/// A reading with nothing in it is a box that says nothing rather than a move
/// that goes wrong — a command that answered with no lines at all is rare and
/// is not a fault in this.
#[test]
fn a_reading_over_nothing_moves_nowhere() {
    let mut reading = Reading::of(Vec::new());

    reading.forward();
    reading.back();

    assert_eq!(reading.window(5, 80), (Vec::new(), 0, 0));
}

/// A box with no room shows nothing and still counts what it has not shown, so
/// the count under it is never a claim that there is nothing.
#[test]
fn a_box_with_no_room_still_counts_what_it_holds() {
    assert_eq!(nine().window(0, 80), (Vec::new(), 0, 9));
}

/// A box is narrower than a personal link on most terminals, and a link that lacks a part
/// opens nothing: every character of it is on the screen, whatever the width.
#[test]
fn a_line_longer_than_the_box_goes_on_in_the_next_row() {
    let link = format!("  http://192.168.1.20:5056/invitation/{}", "k7Q".repeat(14));
    let reading = Reading::of(vec![
        "They choose it at this link:".to_owned(),
        link.clone(),
        String::new(),
        "It works once.".to_owned(),
    ]);
    for across in [20, 54, 82, 200] {
        let (shown, above, below) = reading.window(40, across);

        assert!(
            shown.iter().all(|row| row.chars().count() <= across),
            "{across}: {shown:?}"
        );
        assert!(shown.concat().contains(&link), "{across}: {shown:?}");
        assert!(shown.contains(&String::new()), "{across}: {shown:?}");
        assert_eq!((above, below), (0, 0));
    }
}

/// One line can need more rows than the box has, and its end is reached like that of any
/// other answer: the box moves by the rows it draws.
#[test]
fn the_end_of_a_line_taller_than_the_box_is_reached() {
    let words: Vec<String> = (0..60).map(|at| format!("word{at}")).collect();
    let mut reading = Reading::of(vec![words.join(" ")]);

    let mut read = String::new();
    let (_, _, mut below) = reading.window(3, 20);
    while below > 0 {
        reading.forward();
        let (shown, _, left) = reading.window(3, 20);
        read.push_str(&shown.join(" "));
        assert!(left < below, "moving on shows more of it");
        below = left;
    }

    assert!(read.contains("word59"), "{read}");
}

/// A box made wider holds the same answer in fewer rows, and one that was at the end of it
/// still shows something.
#[test]
fn a_box_that_grew_is_not_left_past_the_end() {
    let mut reading = Reading::of(vec!["word ".repeat(40)]);
    reading.window(3, 20);
    for _ in 0..40 {
        reading.forward();
    }

    let (shown, above, below) = reading.window(3, 400);

    assert_eq!((shown.len(), above, below), (1, 0, 0));
}
