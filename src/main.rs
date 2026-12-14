use std::env;

use fy_pkg::FyPkg;

//use crate::pkg::{pkg_load, print_pkg};
mod pkg;
fn main() {
    //let args_env: Vec<String> = env::args().collect();
    //if args_env.len() != 3 || args_env[1] != "install" {
    //    eprintln!("usage fy install <package>");
    //    return;
    //}
    //match pkg_load(&args_env[2]) {
    //    Ok(pkg) => print_pkg(pkg),
    //    Err(e) => eprintln!("{e}"),
    //}
    let pkg_manager = FyPkg::new(
        "https://ftpmirror.gnu.org/gnu/hello/hello-2.12.1.tar.gz".to_string(),
        "hello-2.12.1".to_string(),
    );
    pkg_manager.fetch();
    pkg_manager.build();
}
