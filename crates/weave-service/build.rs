use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn collect_files(root: &Path, directory: &Path, files: &mut Vec<PathBuf>) {
    let mut entries = fs::read_dir(directory)
        .expect("read embedded static directory")
        .collect::<Result<Vec<_>, _>>()
        .expect("read embedded static entry");
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        if path.is_dir() {
            collect_files(root, &path, files);
        } else if path.is_file() {
            files.push(
                path.strip_prefix(root)
                    .expect("static path prefix")
                    .to_owned(),
            );
        }
    }
}

fn main() {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("manifest directory"));
    let static_root = root.join("static");
    println!("cargo:rerun-if-changed={}", static_root.display());
    let mut files = Vec::new();
    collect_files(&static_root, &static_root, &mut files);
    files.sort();
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("build output directory"))
        .join("embedded_static.rs");
    let mut source = String::from("pub static ASSETS: &[(&str, &[u8])] = &[\n");
    for relative in files {
        let relative = relative.to_string_lossy().replace('\\', "/");
        source.push_str(&format!(
            "    (\"{relative}\", include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/static/{relative}\"))),\n"
        ));
    }
    source.push_str("];\n");
    fs::write(out, source).expect("write embedded static manifest");
}
