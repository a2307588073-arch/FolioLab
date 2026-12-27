fn main() {
    #[cfg(windows)]
    {
        let icon_path = std::path::Path::new("assets/app.ico");
        if !icon_path.exists() {
            let uploaded = std::path::Path::new(
                r"C:\Users\shcool\.gemini\antigravity\brain\5469d749-51c9-4728-b861-d1ec3542e028\.user_uploaded\media_1798265520169_395bff1e.ico",
            );
            if uploaded.exists() {
                let _ = std::fs::create_dir_all("assets");
                let _ = std::fs::copy(uploaded, icon_path);
            }
        }
        println!("cargo:rerun-if-changed=assets/app.ico");
        if icon_path.exists() {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("assets/app.ico");
            if let Err(err) = res.compile() {
                println!("cargo:warning=Failed to embed Windows icon: {err}");
            }
        }
    }
}
