mod client;
mod operator;
mod protocol;
mod render;
mod server;
mod storage;
mod web;
use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use storage::Config;
#[derive(Parser)]
#[command(version)]
struct Cli {
    #[arg(long, global = true, default_value = "specimen.toml")]
    config: PathBuf,
    #[command(subcommand)]
    command: Command,
}
#[derive(Subcommand)]
enum Command {
    Init,
    /// Configure a new foundry interactively
    Setup,
    /// Inspect approved files and write an unpublished manifest for review
    Draft {
        id: String,
        #[arg(long)]
        out: PathBuf,
        #[arg(required = true)]
        fonts: Vec<PathBuf>,
    },
    /// Manage catalog access and descriptions in this terminal
    Admin,
    /// Check storage, metadata and isolated rendering
    Doctor,
    Validate,
    Serve,
    Schema,
    Import {
        manifest: PathBuf,
        #[arg(required = true)]
        fonts: Vec<PathBuf>,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        yes: bool,
    },
    Issue {
        scope: String,
    },
    Revoke {
        id: String,
    },
    Discover {
        foundry: String,
    },
    Search {
        foundry: String,
        #[arg(long, default_value = "")]
        query: String,
    },
    Inspect {
        foundry: String,
        family: String,
    },
    Preview {
        foundry: String,
        family: String,
        style: String,
        #[arg(long)]
        out: PathBuf,
    },
    Mcp {
        foundry: String,
    },
    #[command(hide = true)]
    Worker,
}
fn main() -> Result<()> {
    let cli = Cli::parse();
    use Command::*;
    let load = || Config::load(&cli.config);
    let runtime = || {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(4)
            .enable_all()
            .build()
    };
    match cli.command {
        Worker => render::worker(),
        Setup => operator::setup(&cli.config),
        Draft { id, out, fonts } => runtime()?.block_on(operator::draft(&load()?, id, &out, fonts)),
        Doctor => runtime()?.block_on(operator::doctor(&load()?)),
        Admin => operator::admin(&load()?),
        Init => storage::create(&cli.config, include_bytes!("../examples/foundry.toml")),
        Validate => {
            println!("{} published families", load()?.catalog()?.len());
            Ok(())
        }
        Import {
            manifest,
            fonts,
            dry_run,
            yes,
        } => runtime()?.block_on(load()?.import(&manifest, &fonts, dry_run, yes)),
        Serve => runtime()?.block_on(server::serve(load()?)),
        Issue { scope } => load()?.issue(&scope),
        Revoke { id } => load()?.revoke(&id),
        Schema => {
            use protocol::*;
            macro_rules! emit {
                ($t:ty) => {
                    std::fs::write(
                        concat!("schemas/", stringify!($t), ".json"),
                        serde_json::to_string_pretty(&schemars::schema_for!($t))?,
                    )?
                };
            }
            emit!(Family);
            emit!(Limits);
            emit!(Preview);
            emit!(Proof);
            Ok(())
        }
        other => client::execute(other),
    }
}
