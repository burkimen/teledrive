fn main() {
    tauri_build::build();
    winfsp::build::winfsp_link_delayload();
}
