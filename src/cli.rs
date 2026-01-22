use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "shoplytic")]
#[command(about = "Rust-speed Shopify analytics from CSV exports")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Start the web server with dashboard
    Serve {
        /// Path to Shopify Orders CSV file
        #[arg(short, long)]
        csv: String,
        /// Port to bind the server
        #[arg(short, long, default_value = "8787")]
        port: u16,
        /// Number of days to analyze (0 = all)
        #[arg(short, long, default_value = "0")]
        days: u32,
        /// Timezone offset in hours (e.g., -5 for EST)
        #[arg(short, long, default_value = "0")]
        timezone: i32,
    },
    /// Benchmark CSV parsing and analytics computation
    Bench {
        /// Path to Shopify Orders CSV file
        #[arg(short, long)]
        csv: String,
        /// Number of benchmark runs
        #[arg(short, long, default_value = "20")]
        runs: usize,
        /// Number of warmup runs to discard
        #[arg(short, long, default_value = "3")]
        warmup: usize,
    },
    /// Generate a sample CSV file for testing
    Sample {
        /// Output path for sample CSV
        #[arg(short, long, default_value = "./examples/sample_orders.csv")]
        output: String,
    },
}
