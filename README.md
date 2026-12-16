## Package Manager

### Infos:
- Create /usr/ports/(pkg_name)/PkgFile, i probably gonna do this automatic but for now its not

- See the pkgfile.example in the repo for writing ou generate your PkgFile

- For now is only install and remove commands, and really install in your /usr/bin dir

- Needs root access for writing in /usr/bin and /var/lib/fy/(pkg_name)

- Uses curl, tar and make for downloading, extract and build(all unix tools so doesnt work in windows maybe wsl could work)

- You can generate PkgFiles running the generate.py with packages.toml in the same directory or passing args like --srcdir, --build-system, -f(force).

### Compile:

- You only need a rust compiler, but is recomended using cargo and run all test before

- The tests is gonna copy your ls bin into /tmp/lsfy and copy the syslink /usr/bin/sh to /tmp/shfy and install the tree files in /tmp/fy/(pkg_name)/pkg

```bash
    git clone https://github.com/Fanty1107/fy-pkg.git
    cd fy-pkg
    cargo test

    cargo build --release
```
- Your bin(fy-pkg) is in target/release

### Usage:

```bash
    sudo fy-pkg install (pkg_name)
    sudo fy-pkg remove (pkg_name)
```
