use std::path::Path;
use std::process::Command;

pub const PORTS: &str = "/usr/ports";

#[derive(Debug, Clone)]
pub struct Pkg {
    pub name: String,
    pub version: String,
    pub source: String,
    depends: String,
}
pub fn print_pkg(pkg: &Pkg) {
    println!("name: {}", pkg.name);
    println!("version: {}", pkg.version);
    println!("source: {}", pkg.source);
    println!("depends: {}", pkg.depends);
}

pub fn pkg_load(name: &str) -> Result<Pkg, String> {
    if name.is_empty() || name.contains('/') || name.contains('\0') {
        return Err("Invalid package name".to_string());
    }
    let pkgfile = Path::new(PORTS).join(name).join("PkgFile");
    let pkgfile_str = pkgfile
        .to_str()
        .ok_or_else(|| "invalid path encoding".to_string())?;

    let escaped_path = pkgfile_str.replace('\'', "'\\''");
    let script = format!(
        ". '{escaped_path}' 2>/dev/null || exit 1; \
             printf '%s\\n' \"$name\" \"$version\" \"${{source[*]}}\" \"${{depends[*]}}\""
    );

    let output = Command::new("bash")
        .arg("-c")
        .arg(script)
        .output()
        .map_err(|e| format!("failed to spawn shell: {e}"))?;

    if !output.status.success() {
        return Err(format!("failed to load Pkgfile for '{name}'"));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut lines = stdout.lines();

    let pkg = Pkg {
        name: lines.next().unwrap_or_default().to_string(),
        version: lines.next().unwrap_or_default().to_string(),
        source: lines.next().unwrap_or_default().to_string(),
        depends: lines.next().unwrap_or_default().to_string(),
    };

    if pkg.name.is_empty() {
        return Err(format!("empty package name in Pkgfile for '{name}'"));
    }

    Ok(pkg)
}
