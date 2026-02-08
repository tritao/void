use std::path::PathBuf;

use anyhow::Context;
use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(name = "void", about = "Experimental Rust port tooling for Void")]
struct Cli {
    /// Path to a game.properties file. Defaults to ./game.properties, then embedded default.
    #[arg(long)]
    properties: Option<PathBuf>,

    #[command(subcommand)]
    cmd: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Inspect or query game.properties settings
    Config {
        #[command(subcommand)]
        cmd: ConfigCommand,
    },
}

#[derive(Debug, Subcommand)]
enum ConfigCommand {
    /// Print a few common settings plus total key count
    Show,
    /// Print the value for a single key
    Get { key: String },
    /// Dump all keys as key=value, sorted
    Dump,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let settings = void_core::settings::Settings::load_game_properties(cli.properties.as_deref())
        .context("failed to load game.properties")?;

    match cli.cmd {
        Command::Config { cmd } => match cmd {
            ConfigCommand::Show => {
                println!("keys={}", settings.len());
                println!("server.name={}", settings.get_string("server.name", ""));
                println!("server.revision={}", settings.get_i64("server.revision", 0));
                println!("network.port={}", settings.get_i64("network.port", 0));
                println!("world.id={}", settings.get_i64("world.id", 0));
                println!("world.name={}", settings.get_string("world.name", ""));
                println!(
                    "world.members={}",
                    settings.get_bool_strict("world.members", false)
                );
            }
            ConfigCommand::Get { key } => {
                if let Some(value) = settings.get_or_none(&key) {
                    println!("{value}");
                } else {
                    anyhow::bail!("key not found: {key}");
                }
            }
            ConfigCommand::Dump => {
                for (k, v) in settings.iter() {
                    println!("{k}={v}");
                }
            }
        },
    }

    Ok(())
}
