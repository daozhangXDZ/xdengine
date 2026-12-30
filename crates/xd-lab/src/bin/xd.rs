#[cfg(not(target_arch = "wasm32"))]
#[path = "../cli.rs"]
mod cli;

fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    cli::main();
}
