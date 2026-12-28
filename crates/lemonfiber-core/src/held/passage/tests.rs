use std::io::{ErrorKind, Read as _, Write as _};

use super::{passage, PIECE};

#[test]
fn what_goes_in_comes_out_whole_across_threads() {
    let (mut entrance, mut exit) = passage();
    let whole: Vec<u8> = (0..PIECE * 20 + 7).map(|at| (at % 251) as u8).collect();
    let passed = whole.clone();
    let writing = std::thread::spawn(move || {
        for part in passed.chunks(1000) {
            entrance.write_all(part)?;
        }
        entrance.done()
    });

    let mut read = Vec::new();
    assert!(exit.read_to_end(&mut read).is_ok());

    assert!(writing.join().is_ok_and(|wrote| wrote.is_ok()));
    assert!(read == whole);
    assert_eq!(
        exit.read(&mut [0; 4]).ok(),
        Some(0),
        "its end stays its end"
    );
}

#[test]
fn a_copy_that_breaks_off_is_an_error_and_never_an_end() {
    for wrote in [0, 5, PIECE + 5] {
        let (mut entrance, mut exit) = passage();
        assert!(entrance.write_all(&vec![1; wrote]).is_ok());
        assert!(entrance.flush().is_ok());
        drop(entrance);

        let mut read = Vec::new();
        let broken = exit.read_to_end(&mut read).err();

        assert_eq!(
            broken.map(|error| error.kind()),
            Some(ErrorKind::UnexpectedEof)
        );
        assert_eq!(read.len(), wrote);
    }
}

#[test]
fn a_copy_nobody_archives_any_more_stops() {
    let (mut entrance, exit) = passage();
    drop(exit);
    assert!(
        entrance.write_all(b"rows").is_ok(),
        "it waits for a whole piece"
    );
    let stopped = entrance.done().err();
    assert_eq!(
        stopped.map(|error| error.kind()),
        Some(ErrorKind::BrokenPipe)
    );
}

#[test]
fn a_passage_nothing_goes_through_ends_at_once() {
    let (entrance, mut exit) = passage();
    assert!(entrance.done().is_ok());
    let mut read = Vec::new();
    assert_eq!(exit.read_to_end(&mut read).ok(), Some(0));
}
