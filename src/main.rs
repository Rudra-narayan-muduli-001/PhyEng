use std::process::ExitCode;

#[tokio::main]
async fn main() -> ExitCode {
    match ple_jcode_harness::ple::server::serve().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("PLE server failed: {error}");
            ExitCode::FAILURE
        }
    }
}
