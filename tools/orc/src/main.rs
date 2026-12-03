#![forbid(unsafe_code)]

mod cli;
mod dep_tree;

pub fn main() -> mischief::Result<()> {
    cli::main()
}
