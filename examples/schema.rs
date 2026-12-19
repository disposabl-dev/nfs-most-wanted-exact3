//! The shapes the page build reads: the game's arguments, input and names, and the
//! seed `page.mjs` states.
use nfs_most_wanted_exact3::{TheGame, SEED};

fn main() {
    exact_game_web::schema::print::<TheGame>(SEED);
}
