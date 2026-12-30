//! Writes the list of the core's own settings to standard output.
//!
//! `just core-settings` redirects it to the committed file.

fn main() {
    match serde_json::to_string_pretty(&lemonfiber_core::core_settings()) {
        Ok(rendered) => println!("{rendered}"),
        Err(why) => {
            eprintln!("the core's own settings cannot be written: {why}");
            std::process::exit(1);
        }
    }
}
