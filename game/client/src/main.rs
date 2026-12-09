//! Last One Dry's executable: the game is the library's (`last_one_dry::run`).

#![cfg_attr(not(feature = "dev"), windows_subsystem = "windows")]

fn main() {
    last_one_dry::run();
}
