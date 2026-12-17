#[path = "../windows_app.rs"]
mod windows_app;

fn main() {
    windows_app::embed("bolttorrent-classic", "BoltTorrent Classic");
}
