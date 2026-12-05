use std::process::ExitCode;

fn main() -> ExitCode {
    let code = mcexport::run(
        std::env::args_os(),
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    );
    ExitCode::from(code)
}
