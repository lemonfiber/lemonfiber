//! Runs every command of the contract's examples on the least stack the program may take for
//! one, so a command that takes more overflows it and ends this run. What it says holds for
//! the build it is run in: a release build is the one the program ships as.

use lemonfiber_examples::{gathered_within, HELD};

fn main() {
    match gathered_within(HELD) {
        Ok(_) => println!("every command fits {} KiB of stack", HELD / 1024),
        Err(faults) => {
            eprintln!("the examples cannot be gathered:\n{}", faults.join("\n"));
            std::process::exit(1);
        }
    }
}
