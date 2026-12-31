#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use ifs_animator::graphics;

fn main() {
    let mut args = std::env::args_os().skip(1);
    let (mut open, mut wanted, mut go_on) = (None, None, false);
    while let Some(arg) = args.next() {
        if arg == graphics::CHECK {
            let system = args.next().unwrap_or_default();
            graphics::end(graphics::run_check(&system.to_string_lossy()).is_err() as u32);
        } else if arg == graphics::CONTINUE {
            go_on = true;
        } else if arg == "--graphics" {
            wanted = args.next().and_then(|a| graphics::System::parse(&a.to_string_lossy()));
        } else {
            open = Some(std::path::PathBuf::from(arg));
        }
    }
    ifs_animator::ui::report_panics();
    let mut result = ifs_animator::ui::run(open.clone(), wanted, go_on);
    if result.is_err() && cfg!(windows) && wanted.is_none() {
        // Better slow than not at all.
        result = ifs_animator::ui::run(open, Some(graphics::System::Software), go_on).or(result);
    }
    if let Err(e) = result {
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("IFS Animator")
            .set_description(format!("The program could not start.\n\n{e}"))
            .show();
        std::process::exit(1);
    }
}
