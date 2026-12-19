mod check;
mod contents;
mod documents;
mod edit;
mod failure;
mod fonts;
mod paths;
mod render;
mod server;
mod session;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use rmcp::ServiceExt;

#[derive(Parser)]
#[command(
    name = "docrs-mcp",
    version,
    about = "An MCP server for agents to build, edit, see and check Word and PDF documents, over standard input and output."
)]
struct Cli {
    #[arg(
        long,
        value_name = "DIR",
        default_value = ".",
        help = "The only directory files are read from and written to"
    )]
    root: PathBuf,
    #[arg(
        long = "font-dir",
        value_name = "DIR",
        help = "A directory of extra font files for PDFs (repeatable)"
    )]
    font_dirs: Vec<PathBuf>,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    #[command(hide = true)]
    RenderPages {
        #[arg(long)]
        width: u32,
        #[arg(long, value_delimiter = ',')]
        pages: Vec<u32>,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Some(Command::RenderPages { width, pages }) => render::worker(width, &pages),
        None => serve(&cli.root, cli.font_dirs),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("docrs-mcp: {error}");
            ExitCode::FAILURE
        }
    }
}

type MainResult = Result<(), Box<dyn std::error::Error>>;

#[tokio::main]
async fn serve(root: &std::path::Path, font_dirs: Vec<PathBuf>) -> MainResult {
    let workspace = paths::Workspace::new(root)
        .map_err(|error| format!("--root {}: {error}", root.display()))?;
    let server = server::Server::new(workspace, fonts::Fonts::new(font_dirs));
    server
        .serve(rmcp::transport::stdio())
        .await?
        .waiting()
        .await?;
    Ok(())
}
