use std::cell::RefCell;
use std::io::Read;

use super::awaited;

/// Input that notes when it is first read.
struct Noting<'a> {
    happened: &'a RefCell<Vec<String>>,
    left: &'static [u8],
}

impl Read for Noting<'_> {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        self.happened.borrow_mut().push("read".to_owned());
        self.left.read(into)
    }
}

#[test]
fn what_is_waited_for_is_said_before_anything_is_read() {
    let happened = RefCell::new(Vec::new());
    let mut input = Noting {
        happened: &happened,
        left: b" the first \nthe second\n",
    };

    let given = awaited(
        "two lines",
        &|line| happened.borrow_mut().push(line.to_owned()),
        &mut input,
    );

    assert_eq!(given, " the first \nthe second\n");
    let happened = happened.into_inner();
    assert_eq!(
        happened.first().map(String::as_str),
        Some("waiting for two lines on standard input")
    );
    assert!(happened.iter().skip(1).all(|one| one == "read"));
}
