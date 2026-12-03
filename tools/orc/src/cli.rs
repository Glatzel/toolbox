use std::env;
use std::path::PathBuf;
use std::rc::Rc;

use arbor::indents::UnicodeIndent;
use arbor::renders::LazyRender;
use clap::{Parser, ValueEnum};
use clerk::tracing_subscriber::layer::SubscriberExt;
use clerk::tracing_subscriber::util::SubscriberInitExt;
use clerk::tracing_subscriber::{EnvFilter, Layer};
use path_slash::PathExt;
use strum::Display;

use crate::dep_tree::{DepTree, ScanContext};

#[derive(Debug, Parser)]
#[command(
    author = "Glatzel",
    version,
    about = "Scan a PE or ELF binary for dependencies.",
    long_about = None,
    styles = clap_style::styles()
)]
struct Args {
    #[command(flatten)]
    verbose: clap_verbosity_flag::Verbosity,
    #[arg(
        long,
        short,
        default_value_t = 1,
        help = "Limit the level of dependencies to show, 0 is show all level."
    )]
    limit: usize,
    #[arg(
        long,
        short,
        default_value_t = ShowOption::All,
        help = "Show all dependencies or only missing ones"
    )]
    show_option: ShowOption,
    #[arg(help = "Path to the exe or dll to scan")]
    input: PathBuf,
}

#[derive(Default, Debug, Display, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ShowOption {
    #[default]
    #[strum(serialize = "all")]
    All,
    #[strum(serialize = "missing")]
    Missing,
}

fn execute(args: &Args) -> mischief::Result<()> {
    let abs_path = std::path::absolute(&args.input)?;
    mischief::ensure!(
        abs_path.exists(),
        "Input file does not exist: {}",
        abs_path.display()
    );
    mischief::ensure!(
        abs_path.is_file(),
        "Input path is not a file: {}",
        abs_path.display()
    );

    clerk::info!("Scanning executable: {}", abs_path.to_slash_lossy());

    let file_name = abs_path
        .file_name()
        .ok_or_else(|| mischief::mischief!("Input path has no file name: {}", abs_path.display()))?
        .to_string_lossy();
    let parent = abs_path
        .parent()
        .ok_or_else(|| {
            mischief::mischief!("Input path has no parent directory: {}", abs_path.display())
        })?
        .to_path_buf();

    let ctx = Rc::new(ScanContext::new(args.limit, args.show_option));
    let tree = DepTree::root(
        &file_name,
        Some(parent),
        DepTree::find_link_target(&args.input),
        ctx,
    );
    clerk::debug!("Dependency tree root created");
    let render = LazyRender::new(tree, UnicodeIndent);
    clerk::trace!("Rendering dependency tree");
    println!("{render}");
    Ok(())
}

pub fn main() -> mischief::Result<()> {
    let args = Args::parse();
    let directive = format!("{}={}", env!("CARGO_PKG_NAME"), args.verbose.filter()).parse()?;
    clerk::tracing_subscriber::registry()
        .with(
            clerk::terminal_layer(true).with_filter(
                EnvFilter::builder()
                    .with_default_directive(directive)
                    .from_env_lossy(),
            ),
        )
        .init();
    execute(&args)
}
