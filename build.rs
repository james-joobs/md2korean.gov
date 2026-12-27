// Keep JSON editable in the repository without embedding a megabyte of
// uncompressed labels and repeated keys in each native executable.
use flate2::{Compression, write::DeflateEncoder};
use std::{env, fs::File, io, path::PathBuf};
fn main() -> io::Result<()> {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    windows_resources(&out)?;
    for name in [
        "originals",
        "slots",
        "summary",
        "road",
        "language",
        "advice-stats",
    ] {
        let path = format!("catalog/{name}.json");
        println!("cargo:rerun-if-changed={path}");
        let mut stream = DeflateEncoder::new(
            File::create(out.join(format!("{name}.deflate")))?,
            Compression::best(),
        );
        io::copy(&mut File::open(path)?, &mut stream)?;
        stream.finish()?;
    }
    Ok(())
}

fn windows_resources(out: &std::path::Path) -> io::Result<()> {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
        || env::var_os("CARGO_FEATURE_DESKTOP").is_none()
    {
        return Ok(());
    }
    println!("cargo:rerun-if-changed=ui/windows.rc");
    println!("cargo:rerun-if-changed=ui/app.ico");
    println!("cargo:rerun-if-env-changed=WINDRES");
    let msvc = env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    let object = out.join(if msvc { "app.res" } else { "app.o" });
    let mut rc = if msvc {
        let mut rc = std::process::Command::new("rc.exe");
        rc.args(["/nologo", "/fo"]).arg(&object).arg("windows.rc");
        rc
    } else {
        let mut rc = std::process::Command::new(env::var_os("WINDRES").unwrap_or_else(|| {
            if cfg!(windows) {
                "windres".into()
            } else {
                "x86_64-w64-mingw32-windres".into()
            }
        }));
        rc.args(["-i", "windows.rc", "-O", "coff", "-o"])
            .arg(&object);
        rc
    };
    match rc.current_dir("ui").status() {
        Ok(status) if status.success() => println!("cargo:rustc-link-arg={}", object.display()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            println!("cargo:warning=Windows resource compiler not installed, using default icon")
        }
        _ => return Err(io::Error::other("Windows resource compilation failed")),
    }
    Ok(())
}
