//! Last One Dry: the game, drawn by Shoal.

fn main() {
    let frames = std::env::args()
        .skip_while(|a| a != "--frames")
        .nth(1)
        .and_then(|n| n.parse().ok());
    shoal_app::run("Last One Dry", frames);
}
