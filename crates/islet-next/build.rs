fn islet_version() -> String {
    let manifest_dir = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let lib = manifest_dir.join("../rf-islet/src/lib.rs");
    println!("cargo:rerun-if-changed={}", lib.display());
    if let Ok(text) = std::fs::read_to_string(&lib) {
        for line in text.lines() {
            if let Some(rest) = line.split("VERSION: &str = \"").nth(1)
                && let Some(ver) = rest.split('"').next()
            {
                return ver.to_string();
            }
        }
    }
    std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.1.0".into())
}

fn main() {
    println!("cargo:rerun-if-changed=islet.rc");
    let dir = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let ico = dir.join("../rf-app/assets/rustyfiles.ico");
    println!("cargo:rerun-if-changed={}", ico.display());

    #[cfg(windows)]
    {
        let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
        let out_assets = out.join("assets");
        let _ = std::fs::create_dir_all(&out_assets);
        let _ = std::fs::copy(&ico, out_assets.join("islet.ico"));

        let ver = islet_version();
        let nums: Vec<u32> = ver.split(['.', '-', '+']).take(3).map(|p| p.parse().unwrap_or(0)).collect();
        let commas = format!("{},{},{},0", nums.first().unwrap_or(&0), nums.get(1).unwrap_or(&0), nums.get(2).unwrap_or(&0));
        let text = std::fs::read_to_string(dir.join("islet.rc"))
            .expect("read islet.rc")
            .replace("0,1,0,0", &commas)
            .replace("\"0.1.0\"", &format!("\"{ver}\""));
        let copy = out.join("islet.rc");
        std::fs::write(&copy, text).expect("write islet.rc");
        embed_resource::compile_for(&copy, ["islet"], embed_resource::NONE).manifest_optional().expect("embed resources");
    }
}
