use std::env;

use fy_pkg::pkg::pkg_load;
use fy_pkg::{Dirs, FyPkg};

fn main() {
    let args_env: Vec<String> = env::args().collect();
    if args_env.len() != 3 || args_env[1] != "install" {
        eprintln!("usage fy install <package>");
        return;
    }
    match pkg_load(&args_env[2]) {
        Ok(pkg) => {
            //print_pkg(&pkg);
            let dirs = Dirs::new(&pkg);
            let pkg_mananager = FyPkg::new(pkg.clone(), dirs);

            println!("=======> building: {} {}", pkg.name, pkg.version);
            pkg_mananager.build();
        }
        Err(e) => eprintln!("{e}"),
    }
}
