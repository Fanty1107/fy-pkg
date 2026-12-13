use std::process::{Command, Output};

fn show_output(out: Output, cmd: &str) {
    if !out.stderr.is_empty() {
        match std::str::from_utf8(&out.stderr) {
            Ok(text) => println!("{}", text),
            Err(e) => eprintln!("Error in converting bytes: {e}"),
        }
    }
    match std::str::from_utf8(&out.stdout) {
        Ok(text) => println!("{}", text),
        Err(e) => eprintln!("Error in converting bytes: {e}"),
    }
    println!("Status code from {}: {}", cmd, out.status);
}
fn fetch(url: String) {
    let args = ["-fL", "-#", "-O", url.as_str()];
    run(None, "curl", Some(&args));
}
//tar -xf (tar file)
//change dir to the unziped file and run
// ./configure --prefix=/usr
// make
fn build(pkg_name: &str) {
    let archive = format!("{pkg_name}.tar.gz");
    let tar_args = ["-xf", archive.as_str()];
    let config_args = ["--prefix=/usr"];

    run(None, "tar", Some(&tar_args));
    run(Some(pkg_name), "./configure", Some(&config_args));
    run(Some(pkg_name), "make", None);
}
fn run(dir: Option<&str>, cmd: &str, args: Option<&[&str]>) {
    match dir {
        Some(path) => {
            let out = Command::new(cmd)
                .current_dir(path)
                .args(args.unwrap_or(&[]))
                .output()
                .map_err(|e| eprintln!("Error in creating process: {e}"));
            match out {
                Ok(o) => {
                    show_output(o, cmd);
                    return;
                }
                Err(_) => {
                    eprintln!("Error on show to stdout");
                    return;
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
        Ok(out) => show_output(out, cmd),
        Err(_) => eprintln!("Error on show to stdout"),
    }
}

fn main() {
    fetch("https://ftpmirror.gnu.org/gnu/hello/hello-2.12.1.tar.gz".to_string());
    build("hello-2.12.1");
}
