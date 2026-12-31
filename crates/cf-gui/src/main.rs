#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(e) = cf_gui::run_gui_from_args(&args) {
        rfd::MessageDialog::new()
            .set_title("Combo Forge")
            .set_description(format!("Combo Forge could not start:\n{e}"))
            .set_level(rfd::MessageLevel::Error)
            .show();
    }
}
