use clap::{Parser, Subcommand};
use micu_devtools::{Result, engineering, repository};
use serde_json::Value;
use std::path::PathBuf;

fn default_binary() -> PathBuf {
    PathBuf::from("target/debug").join(format!("micu-image-mcp{}", std::env::consts::EXE_SUFFIX))
}

#[derive(Parser)]
#[command(about = "Rust verification and repository engineering tools")]
struct Cli {
    #[command(subcommand)]
    command: Task,
}

#[derive(Subcommand)]
enum Task {
    Smoke {
        #[arg(long,default_value_os_t=default_binary())]
        binary: PathBuf,
    },
    Stress {
        #[arg(long,default_value_os_t=default_binary())]
        binary: PathBuf,
        #[arg(long, default_value_t = 4)]
        processes: usize,
        #[arg(long, default_value_t = 1)]
        rounds: usize,
        #[arg(long)]
        output: Option<PathBuf>,
    },
    SourceAudit {
        #[arg(long, default_value = ".")]
        root: PathBuf,
    },
    ReleaseCheck {
        #[arg(long, default_value = ".")]
        root: PathBuf,
        #[arg(long)]
        tag: Option<String>,
        #[arg(long)]
        github_output: Option<PathBuf>,
    },
    MaintainBranches {
        #[arg(long, default_value = "Subaru486desuwa/micu-image-mcp")]
        repo: String,
        #[arg(long)]
        event: Option<PathBuf>,
        #[arg(long)]
        apply: bool,
    },
}

fn run() -> Result<Value> {
    Ok(match Cli::parse().command {
        Task::Smoke { binary } => engineering::smoke(&binary.canonicalize()?)?,
        Task::Stress {
            binary,
            processes,
            rounds,
            output,
        } => {
            let value = engineering::stress(&binary.canonicalize()?, processes, rounds)?;
            if let Some(output) = output {
                engineering::write_report(&output, &value)?;
            }
            value
        }
        Task::SourceAudit { root } => repository::source_audit(&root)?,
        Task::ReleaseCheck {
            root,
            tag,
            github_output,
        } => repository::release_check(&root, tag.as_deref(), github_output.as_deref())?,
        Task::MaintainBranches { repo, event, apply } => {
            repository::maintain_branches(&repo, event.as_deref(), apply)?
        }
    })
}

fn main() {
    match run() {
        Ok(value) => println!("{value}"),
        Err(error) => {
            eprintln!("micu-devtools: {error}");
            std::process::exit(1);
        }
    }
}
