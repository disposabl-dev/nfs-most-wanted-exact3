//! The game in a window: `cargo run`. `cargo run -- --held --ticks 60 --hash` runs
//! it with no window and prints the hash it ran to; add `--screenshot frame.png` to
//! inspect a deterministic render.
#![forbid(unsafe_code)]

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::process::ExitCode {
    use exact_game_native::{run, Options, Start};
    use nfs_most_wanted_exact3::{bindings, Args, TheGame, IDENTITY, SEED};
    use exact_game_web::WebGame;

    let start = Start::new(IDENTITY, Args::default())
        .seed(SEED)
        .producers(<TheGame as WebGame>::producers);
    run::<TheGame>(Options {
        title: "Nfs Most Wanted Exact3",
        start,
        bindings: Some(bindings()),
        size: [960.0, 540.0],
    })
}

#[cfg(target_arch = "wasm32")]
fn main() {}
