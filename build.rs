use std::{env, fs, path::PathBuf, process::Command};

#[path = "assets/icon.rs"]
mod icon;

fn main() {
    println!("cargo:rerun-if-changed=assets");
    println!("cargo:rerun-if-env-changed=RC");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let product = include_str!("assets/product.txt").trim();
    println!("cargo:rustc-env=PRODUCT={product}");
    let version = env!("CARGO_PKG_VERSION");
    let numbers = version.replace('.', ",");
    fs::write(out.join("app.ico"), icon::make()).unwrap();
    let manifest = include_str!("assets/app.manifest")
        .replace("@PRODUCT@", product)
        .replace("@VERSION@", version);
    fs::write(out.join("app.manifest"), manifest).unwrap();
    fs::write(
        out.join("app.rc"),
        format!(
            r#"#pragma code_page(65001)
LANGUAGE 9,1
1 24 "app.manifest"
1 ICON "app.ico"
1 VERSIONINFO
FILEVERSION {numbers},0
PRODUCTVERSION {numbers},0
FILEFLAGSMASK 0x3fL
FILEFLAGS 0
FILEOS 0x40004L
FILETYPE 1
FILESUBTYPE 0
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904B0"
  BEGIN
   VALUE "FileDescription", "{product} – Disk space analyzer\0"
   VALUE "FileVersion", "{version}.0\0"
   VALUE "ProductName", "{product}\0"
   VALUE "ProductVersion", "{version}\0"
   VALUE "InternalName", "{product}\0"
   VALUE "OriginalFilename", "{product}-{version}-x64.exe\0"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x409, 1200
 END
END
"#
        ),
    )
    .unwrap();
    let rc = env::var_os("RC").map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(env::var_os("ProgramFiles(x86)").expect("Windows SDK"))
            .join(r"Windows Kits\10\bin\10.0.26100.0\x64\rc.exe")
    });
    let status = Command::new(rc)
        .current_dir(&out)
        .args(["/nologo", "/fo", "app.res", "app.rc"])
        .status()
        .expect("Windows SDK 10.0.26100.0 oder RC setzen");
    assert!(status.success(), "rc.exe failed");
    println!(
        "cargo:rustc-link-arg-bin=rustytree={}",
        out.join("app.res").display()
    );
    println!("cargo:rustc-link-arg-bin=rustytree=/MANIFEST:NO");
}
