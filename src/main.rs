#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let open = std::env::args_os().nth(1).map(std::path::PathBuf::from);
    if let Err(e) = ifs_animator::ui::run(open) {
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("IFS Animator")
            .set_description(format!("The program could not start.\n\n{e}"))
            .show();
        std::process::exit(1);
    }
}
