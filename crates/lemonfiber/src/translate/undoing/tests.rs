use lemonfiber_core::app::Command;
use lemonfiber_core::app::putting_back::Agreed;
use lemonfiber_core::instant::Instant;

use super::undoing;

#[test]
fn a_run_is_put_back_with_the_yes_the_command_line_gave_and_no_other() {
    let at = Instant::from_seconds(1000);
    for (yes, agreed) in [(true, Agreed::Standing), (false, Agreed::Unasked)] {
        assert_eq!(
            undoing(at, yes),
            Command::Undo {
                run: Some(at),
                agreed
            }
        );
    }
}
