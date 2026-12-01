fn main() {
    // Embeds the exe icon (Explorer, taskbar, right-click menu). A no-op for non-Windows targets.
    println!("cargo:rerun-if-changed=assets");
    embed_resource::compile("assets/flipit.rc", embed_resource::NONE).manifest_required().unwrap();
}
