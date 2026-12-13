use fy_pkg::FyPkg;

fn main() {
    let pkg_manager = FyPkg::new(
        "https://ftpmirror.gnu.org/gnu/hello/hello-2.12.1.tar.gz".to_string(),
        "hello-2.12.1".to_string(),
    );
    pkg_manager.fetch();
    pkg_manager.build();
}
