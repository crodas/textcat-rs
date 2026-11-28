//! Trains one category per `*.sample` file in a directory and writes them to a
//! JSON file that [`textcat::category::load`] reads back.

use std::{env, process::ExitCode};
use textcat::category::learn_from_directory;

/// Exits non-zero rather than panicking, so a shell driving this can tell a
/// bad invocation from a crash.
fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();

    let (samples, output) = match args.as_slice() {
        [_, samples, output] => (samples, output),
        _ => {
            let program = args.first().map(String::as_str).unwrap_or("learn");

            eprintln!("usage: {program} <sample-directory> <output.json>");
            return ExitCode::FAILURE;
        }
    };

    let categories = match learn_from_directory(samples) {
        Ok(categories) => categories,
        Err(error) => {
            eprintln!("learn: {error}");
            return ExitCode::FAILURE;
        }
    };

    if let Err(error) = categories.persist(output) {
        eprintln!("learn: {error}");
        return ExitCode::FAILURE;
    }

    println!("{output} has been created");

    ExitCode::SUCCESS
}
