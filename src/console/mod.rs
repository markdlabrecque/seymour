mod change_password;
mod create_user;
mod inspire;
mod list_users;

use laravel::console::Console;
use laravel::schedule::{self, Schedule};
use laravel::validation::InvalidInput;

fn print_errors(console: &mut Console, invalid: &InvalidInput) {
    for message in invalid.errors().values().flatten() {
        console.error(message);
    }
}

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
}
