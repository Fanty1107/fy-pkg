use std::env;

use fy_pkg::pkg::pkg_load;
use fy_pkg::{Dirs, FyPkg};

fn main() {
    let args_env: Vec<String> = env::args().collect();
    let install_or_not = if args_env.len() == 3 && args_env[1] == "install" {
        true
    } else if args_env.len() == 3 && args_env[1] == "remove" {
        println!("Removing pkg: {}", args_env[2]);
        false
    } else {
        eprintln!("usage: fy install/remove <package>");
        return;
    };
    match pkg_load(&args_env[2]) {
        Ok(pkg) => {
            let dirs = Dirs::new(&pkg);
            let pkg_manager = FyPkg::new(pkg.clone(), dirs);
            if !install_or_not {
                match pkg_manager.remove_package() {
                    Ok(_) => {
                        println!("Successfully removed");
                        return;
                    }
                    Err(e) => {
                        eprintln!("Error: {e}");
                        return;
                    }
                }
            }

            println!("=======> building: {} {}", pkg.name, pkg.version);
            pkg_manager.build();
            println!("=======> Installing: {} {}", pkg.name, pkg.version);
            match pkg_manager.install_files() {
                Ok(_) => println!("Successfully installed"),
                Err(e) => eprintln!("Error: {e}"),
            };
        }
        Err(e) => eprintln!("{e}"),
    }
}
#[cfg(test)]
mod tests {
    use std::io::{BufWriter, stdout};
    use std::path::Path;

    use fy_pkg::file_utils::{copy_file, copy_link, install_tree};
    #[test]
    fn cpy_files() {
        match copy_file("/usr/bin/ls", "/tmp/lsfy", 0755) {
            Ok(_) => println!("Copy file works"),
            Err(_) => panic!(),
        }
        match copy_link("/usr/bin/sh", "/tmp/shfy") {
            Ok(_) => println!("Copy link works"),
            Err(_) => panic!(),
        }
    }
    #[test]
    fn install_tree_tst() {
        match install_tree(
            Path::new("/tmp/fy/hello/pkg"),
            Path::new(""),
            &mut BufWriter::new(stdout()),
        ) {
            Ok(_) => println!("Install tree works"),
            Err(_) => panic!(),
        }
    }
}
