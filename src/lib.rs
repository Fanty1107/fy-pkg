use std::process::{Command, Output, abort};

pub struct FyPkg {
    url: String,
    file_name: String,
}

enum ResultPkg {
    ProcessOk,
    ProcessErr,
}

pub fn show_output(out: &Output, cmd: &str) {
    if !out.stderr.is_empty() {
        match std::str::from_utf8(&out.stderr) {
            Ok(text) => print!("{}", text),
            Err(e) => eprintln!("Error in converting bytes: {e}"),
        }
    }
    match std::str::from_utf8(&out.stdout) {
        Ok(text) => print!("{}", text),
        Err(e) => eprintln!("Error in converting bytes: {e}"),
    }
    print!("Status code from {}: {}", cmd, out.status);
}
fn run(dir: Option<&str>, cmd: &str, args: Option<&[&str]>) -> ResultPkg {
    match dir {
        Some(path) => {
            let out = Command::new(cmd)
                .current_dir(path)
                .args(args.unwrap_or(&[]))
                .output()
                .map_err(|e| eprintln!("Error in creating process: {e}"));
            match out {
                Ok(o) => {
                    show_output(&o, cmd);
                    if o.status.success() {
                        return ResultPkg::ProcessOk;
                    } else {
                        return ResultPkg::ProcessErr;
                    }
                }
                Err(_) => {
                    eprintln!("Error on show to stdout");
                    return ResultPkg::ProcessErr;
                }
            }
        }
        None => {}
    }
    let out_cmd = Command::new(cmd)
        .args(args.unwrap_or(&[]))
        .output()
        .map_err(|e| eprintln!("Error in creating process {cmd}: {e}"));
    match out_cmd {
        Ok(out) => {
            show_output(&out, cmd);
            if out.status.success() {
                return ResultPkg::ProcessOk;
            } else {
                return ResultPkg::ProcessErr;
            }
        }
        Err(_) => eprintln!("Error on get output from process: {cmd}"),
    }
    ResultPkg::ProcessOk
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
