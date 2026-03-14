use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    maybe_copy_android_pdfium();
    tauri_build::build();
}

fn maybe_copy_android_pdfium() {
    println!("cargo:rerun-if-changed=libs/pdfium/android-x64/libpdfium.so");
    println!("cargo:rerun-if-changed=libs/pdfium/android-arm64/libpdfium.so");

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "android" {
        return;
    }

    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let (src_subdir, abi_dir) = match target_arch.as_str() {
        "x86_64" => ("android-x64", "x86_64"),
        "aarch64" => ("android-arm64", "arm64-v8a"),
        _ => {
            println!(
                "cargo:warning=未为当前 Android 架构 {} 配置 pdfium 拷贝规则",
                target_arch
            );
            return;
        }
    };

    let source = PathBuf::from("libs")
        .join("pdfium")
        .join(src_subdir)
        .join("libpdfium.so");
    let dest_dir = PathBuf::from("gen")
        .join("android")
        .join("app")
        .join("src")
        .join("main")
        .join("jniLibs")
        .join(abi_dir);
    let dest = dest_dir.join("libpdfium.so");

    if !source.exists() {
        println!(
            "cargo:warning=未找到本地 Pdfium 库文件: {}",
            source.display()
        );
        return;
    }

    if let Err(err) = fs::create_dir_all(&dest_dir) {
        println!(
            "cargo:warning=创建 Android jniLibs 目录失败 {}: {}",
            dest_dir.display(),
            err
        );
        return;
    }

    match fs::copy(&source, &dest) {
        Ok(_) => {
            println!(
                "cargo:warning=已复制 Pdfium: {} -> {}",
                source.display(),
                dest.display()
            );
        }
        Err(err) => {
            println!(
                "cargo:warning=复制 Pdfium 失败 {} -> {}: {}",
                source.display(),
                dest.display(),
                err
            );
        }
    }
}
