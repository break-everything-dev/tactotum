//! The program `tactotum-window`.

fn main() -> std::process::ExitCode {
    std::process::ExitCode::from(u8::try_from(tactotum_window::run()).unwrap_or(1))
}
