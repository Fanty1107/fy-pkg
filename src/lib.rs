use crate::file_utils::install_tree;
use crate::pkg::{PORTS, Pkg};
use std::fs::{DirBuilder, File};
use std::io::{self, BufRead, BufReader, BufWriter};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio, abort};
use std::{env, thread};
pub mod file_utils;
pub mod pkg;

#[cfg(unix)]
use std::os::unix::fs::DirBuilderExt;

const WORK: &str = "/tmp/fy";
const DB: &str = "/var/lib/fy";

pub struct Dirs {
    work: PathBuf,
    src: PathBuf,
    pkg: PathBuf,
}
impl Dirs {
    pub fn new(package: &Pkg) -> Self {
        Self {
            // /tmp/fy/hello
            work: PathBuf::new().join(WORK).join(package.name.clone()),
            // /tmp/fy/hello/src
            src: PathBuf::new()
                .join(WORK)
                .join(package.name.clone())
                .join("src"),
            // /tmp/fy/hello/pkg
            pkg: PathBuf::new()
                .join(WORK)
                .join(package.name.clone())
                .join("pkg"),
        }
    }
}

pub struct FyPkg {
    dirs: Dirs,
    pkg: Pkg,
}

enum ResultPkg {
    ProcessOk,
    ProcessErr,
}
fn extract_filename(url: &str) -> Option<&str> {
    let without_fragment = url.split('#').next()?;
    let without_query = without_fragment.split('?').next()?;
    let filename = without_query.rsplit('/').next()?;

    if filename.is_empty() {
        None
    } else {
        Some(filename)
    }
}

fn run(dir: Option<&str>, cmd: &str, args: Option<&[&str]>) -> ResultPkg {
    let mut command = Command::new(cmd);

    if let Some(path) = dir {
        command.current_dir(path);
    }

    command
        .args(args.unwrap_or(&[]))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = match command.spawn() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error in creating process {cmd}: {e}");
            return ResultPkg::ProcessErr;
        }
    };

    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();

    let stdout_handle = thread::spawn(move || {
        if let Some(out) = stdout_pipe {
            let mut reader = BufReader::new(out);
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line) {
                    Ok(0) => break, // EOF
                    Ok(_) => {
                        print!("{}", line);
                    }
                    Err(e) => {
                        eprintln!("Error reading stdout: {e}");
                        break;
                    }
                }
            }
        }
    });

    let stderr_handle = thread::spawn(move || {
        if let Some(err) = stderr_pipe {
            let mut reader = BufReader::new(err);
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line) {
                    Ok(0) => break, // EOF
                    Ok(_) => {
                        eprint!("{}", line);
                    }
                    Err(e) => {
                        eprintln!("Error reading stderr: {e}");
                        break;
                    }
                }
            }
        }
    });

    let _ = stdout_handle.join();
    let _ = stderr_handle.join();

    match child.wait() {
        Ok(status) => {
            println!("\x1b[32mStatus code from {}:\n{}\x1b[0m", cmd, status);
            if status.success() {
                ResultPkg::ProcessOk
            } else {
                ResultPkg::ProcessErr
            }
        }
        Err(e) => {
            eprintln!("\x1b[31mError waiting for process {cmd}:\n{e}\x1b[0m");
            ResultPkg::ProcessErr
        }
    }
}
impl FyPkg {
    //tar -xf (tar file)
    //change dir to the unziped file and run
    // ./configure --prefix=/usr
    // make
    pub fn new(package: Pkg, directorys: Dirs) -> Self {
        Self {
            pkg: package,
            dirs: directorys,
        }
    }
    pub fn fetch(&self) {
        let args = ["-fL", "-#", "-O", self.pkg.source.as_str()];
        let result_run = run(
            Some(self.dirs.src.to_str().unwrap_or("/tmp/undef")),
            "curl",
            Some(&args),
        );
        match result_run {
            ResultPkg::ProcessOk => {}
            //if fail on curl we abort the pkg
            ResultPkg::ProcessErr => abort(),
        }
    }
    pub fn build(&self) {
        let archive = extract_filename(&self.pkg.source).expect("Error in get source url");
        let tar_args = ["-xf", archive];

        let clean = ["-rf", self.dirs.work.to_str().unwrap_or("/tmp/undef")];
        let mkdir = [
            "-p",
            self.dirs.src.to_str().unwrap_or("/tmp/undef"),
            self.dirs.pkg.to_str().unwrap_or("/tmp/undef"),
        ];

        match run(None, "rm", Some(&clean)) {
            ResultPkg::ProcessErr => return,
            _ => {}
        }
        match run(None, "mkdir", Some(&mkdir)) {
            ResultPkg::ProcessErr => return,
            _ => {}
        }
        self.fetch();
        //extract with tar
        match run(
            Some(self.dirs.src.to_str().unwrap_or("/tmp/undef")),
            "tar",
            Some(&tar_args),
        ) {
            ResultPkg::ProcessErr => return,
            _ => {}
        }
        let command = format!("set -e; . {}/{}/PkgFile; build", PORTS, self.pkg.name);
        unsafe {
            env::set_var("SRC", self.dirs.src.to_str().unwrap_or("/tmp/undef"));
            env::set_var("PKG", self.dirs.pkg.to_str().unwrap_or("/tmp/undef"));
        }
        let script = ["-c", command.as_str()];
        match run(
            Some(self.dirs.src.to_str().unwrap_or("/tmp/undef")),
            "sh",
            Some(&script),
        ) {
            ResultPkg::ProcessErr => abort(),
            _ => {}
        }
    }
    #[cfg(unix)]
    pub fn install_files(&self) -> io::Result<()> {
        let work = Path::new(WORK);
        let db = Path::new(DB);
        let pkg_dir = work.join(&self.pkg.name).join("pkg");
        let manifest_path = db.join(&self.pkg.name);

        let mut db_builder = DirBuilder::new();
        db_builder.mode(0o755);
        if let Err(e) = db_builder.create(db) {
            if e.kind() != io::ErrorKind::AlreadyExists {
                return Err(e);
            }
        }
        let file = File::create(&manifest_path).map_err(|err| {
            eprintln!("{}: {}", manifest_path.display(), err);
            err
        })?;

        let mut manifest = BufWriter::new(file);
        install_tree(&pkg_dir, Path::new("/"), &mut manifest)
    }
    pub fn remove_package(&self) -> io::Result<()> {
        let manifest_path = Path::new(DB).join(&self.pkg.name);

        let file = match File::open(&manifest_path) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                eprintln!("{}: not installed", &self.pkg.name);
                return Err(e);
            }
            Err(e) => return Err(e),
        };

        let mut paths: Vec<PathBuf> = Vec::new();
        for line_res in BufReader::new(file).lines() {
            let line = line_res?;
            let trimmed = line.trim_end_matches('\r');
            if !trimmed.is_empty() {
                paths.push(PathBuf::from(trimmed));
            }
        }

        for path in paths.iter().rev() {
            match std::fs::symlink_metadata(path) {
                Ok(meta) => {
                    let res = if meta.file_type().is_dir() {
                        std::fs::remove_dir(path)
                    } else {
                        std::fs::remove_file(path)
                    };
                    if let Err(err) = res {
                        match err.kind() {
                            io::ErrorKind::NotFound | io::ErrorKind::DirectoryNotEmpty => {}
                            _ => eprintln!("{}: {}", path.display(), err),
                        }
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => {
                    eprintln!("{}: {}", path.display(), e);
                }
            }
        }
        std::fs::remove_file(&manifest_path)?;
        Ok(())
    }
}
