use std::process::{Command, Output, abort, Stdio};
use std::io::{BufRead, BufReader};
use std::thread;

pub struct FyPkg {
    url: String,
    //auto format with .tar.gz in build()
    file_name: String,
}

enum ResultPkg {
    ProcessOk,
    ProcessErr,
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
    pub fn new(url_: String, file: String) -> Self {
        Self {
            url: url_,
            file_name: file,
        }
    }
    pub fn fetch(&self) {
        let args = ["-fL", "-#", "-O", self.url.as_str()];
        let result_run = run(None, "curl", Some(&args));
        match result_run {
            ResultPkg::ProcessOk => {}
            //if fail on curl we abort the pkg
            ResultPkg::ProcessErr => abort(),
        }
    }
    pub fn build(&self) {
        let archive = format!("{}.tar.gz", self.file_name);
        let tar_args = ["-xf", archive.as_str()];
        let config_args = ["--prefix=/usr"];
        let install_args = ["DESTDIR=/tmp/pkg", "install"];

        //run(dir, command, args)
        let result_tar = run(None, "tar", Some(&tar_args));
        match result_tar {
            ResultPkg::ProcessOk => {}
            ResultPkg::ProcessErr => return,
        }
        let result_config = run(Some(&self.file_name), "./configure", Some(&config_args));
        match result_config {
            ResultPkg::ProcessOk => {}
            ResultPkg::ProcessErr => return,
        }
        //Copying files to /tmp/pkg
        let _ = run(Some(&self.file_name), "make", Some(&install_args));
    }
}
