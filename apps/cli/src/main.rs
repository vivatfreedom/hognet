use std::process::ExitCode;

fn main() -> ExitCode {
    match hognet_cli::run_from(std::env::args_os()) {
        Ok(output) => {
            println!("{output}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            let _ = error.print();
            ExitCode::from(2)
        }
    }
}
