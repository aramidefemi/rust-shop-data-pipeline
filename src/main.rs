use clap::Parser;
use shoplytic::{run_bench, run_sample, run_server, Cli, Command};

#[cfg(feature = "fast-alloc")]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();

    match cli.command {
        Command::Serve { csv, port, days, timezone } => {
            let rt = tokio::runtime::Runtime::new()?;
            rt.block_on(run_server(csv, port, days, timezone))?;
        }
        Command::Bench { csv, runs, warmup } => {
            run_bench(csv, runs, warmup)?;
        }
        Command::Sample { output } => {
            run_sample(output)?;
        }
    }

    Ok(())
}
