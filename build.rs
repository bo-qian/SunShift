use std::{env, fs, path::PathBuf};
fn main() {
    for file in ["cities.tsv", "app.manifest", "SunShift.ico"] {
        println!("cargo:rerun-if-changed=assets/{file}");
    }
    let mut licenses = String::new();
    for file in [
        "LICENSE",
        "docs/GeoNames.txt",
        "docs/THIRD_PARTY_NOTICES.md",
    ] {
        println!("cargo:rerun-if-changed={file}");
        licenses.push_str(&fs::read_to_string(file).unwrap());
        licenses.push_str("\n\n");
    }
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    fs::write(
        out.join("licenses.bin"),
        miniz_oxide::deflate::compress_to_vec(licenses.as_bytes(), 9),
    )
    .unwrap();
    let raw = fs::read_to_string("assets/cities.tsv").unwrap();
    let mut rows: Vec<_> = raw.lines().collect();
    rows.sort_by_cached_key(|r| {
        std::cmp::Reverse(r.split('\t').nth(8).unwrap().parse::<u64>().unwrap_or(0))
    });
    let packed = miniz_oxide::deflate::compress_to_vec(rows.join("\n").as_bytes(), 9);
    fs::write(
        PathBuf::from(env::var("OUT_DIR").unwrap()).join("places.bin"),
        packed,
    )
    .unwrap();
    winresource::WindowsResource::new()
        .set_icon("assets/SunShift.ico")
        .set_manifest_file("assets/app.manifest")
        .set("ProductName", "SunShift")
        .set("FileDescription", "SunShift")
        .set("OriginalFilename", "SunShift.exe")
        .set("LegalCopyright", "Copyright © 2026 Bo Qian")
        .set("CompanyName", "Bo Qian")
        .compile()
        .unwrap();
}
