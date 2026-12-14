use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, symlink};

pub fn copy_file(from: impl AsRef<Path>, to: impl AsRef<Path>, mode: u32) -> io::Result<()> {
    let to_path = to.as_ref();
    let mut input = File::open(from)?;

    match fs::remove_file(to_path) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    let mut options = OpenOptions::new();
    options.write(true).create(true);

    #[cfg(unix)]
    {
        options.mode(mode);
    }

    let mut output = options.open(to_path)?;
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let count = input.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        output.write_all(&buffer[..count])?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        output.set_permissions(fs::Permissions::from_mode(mode))?;
    }
    Ok(())
}
#[cfg(unix)]
pub fn copy_link(from: impl AsRef<Path>, to: impl AsRef<Path>) -> io::Result<()> {
    let to_path = to.as_ref();
    let target = fs::read_link(from)?;

    match fs::remove_file(to_path) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    symlink(&target, to_path)
}
fn join_staging_path(staging: &Path, path: &Path) -> PathBuf {
    match path.strip_prefix("/") {
        Ok(rel) if !rel.as_os_str().is_empty() => staging.join(rel),
        Ok(_) => staging.to_path_buf(),
        Err(_) => staging.join(path),
    }
}

#[cfg(unix)]
pub fn install_tree<W: Write>(staging: &Path, path: &Path, manifest: &mut W) -> io::Result<()> {
    let dir_path = join_staging_path(staging, path);

    for entry_res in fs::read_dir(&dir_path)? {
        let entry = entry_res?;
        let file_name = entry.file_name();

        if file_name == "." || file_name == ".." {
            continue;
        }

        let dest = path.join(&file_name);
        let from = join_staging_path(staging, &dest);

        let info = fs::symlink_metadata(&from)?;
        let file_type = info.file_type();
        let mode = info.mode();

        writeln!(manifest, "{}", dest.display())?;

        let step_result = if file_type.is_dir() {
            let mut dir_builder = DirBuilder::new();
            dir_builder.mode(mode);
            if let Err(e) = dir_builder.create(&dest) {
                if e.kind() != io::ErrorKind::AlreadyExists {
                    return Err(e);
                }
            }
            install_tree(staging, &dest, manifest)
        } else if file_type.is_symlink() {
            copy_link(&from, &dest)
        } else {
            copy_file(&from, &dest, mode)
        };

        if let Err(err) = step_result {
            eprintln!("{}: {}", dest.display(), err);
            return Err(err);
        }
    }

    Ok(())
}
