#!/usr/bin/env python3
"""PkgFile generator.

With no arguments: reads ./packages.toml (or the one next to this script) and
generates /usr/ports/<name>/PkgFile for EVERY package listed.

With arguments: generates a single package.
    ./gen_pkgfile.py hello 2.12.1 -s https://ftpmirror.gnu.org/gnu/hello/hello-2.12.1.tar.gz

If no manifest exists, a sample packages.toml is created.

Every generated PkgFile is plain shell (bash/sh commands only) and is
syntax-checked with `bash -n` before being written.
"""

import argparse
import shutil
import subprocess
import sys
import tarfile
import tempfile
import urllib.request
from pathlib import Path
from urllib.parse import urlsplit, urlunsplit

try:
    import tomllib  # Python 3.11+
except ModuleNotFoundError:  # pragma: no cover
    try:
        import tomli as tomllib
    except ModuleNotFoundError:
        tomllib = None

DEFAULT_PORTS_DIR = "/usr/ports"
MANIFEST_NAME = "packages.toml"
STRIP_DOCS_PATHS = ["usr/share/info", "usr/share/locale"]

# {srcdir} and {args} are filled in here; $PKG, $name and $version stay
# literal so the shell expands them at build time. Only plain shell commands.
BUILD_TEMPLATES = {
    "autotools": """\
    cd {srcdir}
    ./configure --prefix=/usr{args}
    make
    make DESTDIR=$PKG install""",
    "cmake": """\
    cmake -S {srcdir} -B build \\
        -DCMAKE_INSTALL_PREFIX=/usr \\
        -DCMAKE_BUILD_TYPE=Release{args}
    cmake --build build
    DESTDIR=$PKG cmake --install build""",
    "meson": """\
    meson setup build {srcdir} --prefix=/usr --buildtype=release{args}
    ninja -C build
    DESTDIR=$PKG ninja -C build install""",
    "make": """\
    cd {srcdir}
    make{args}
    make DESTDIR=$PKG PREFIX=/usr install""",
    "python": """\
    cd {srcdir}
    python -m pip install --no-deps --no-build-isolation \\
        --root=$PKG --prefix=/usr .""",
    "custom": """\
    cd {srcdir}
    # TODO: build commands
    make
    make DESTDIR=$PKG install""",
}

# Auto-detection priority: (file in the source root, build system)
DETECTION_RULES = [
    ("configure", "autotools"),
    ("meson.build", "meson"),
    ("CMakeLists.txt", "cmake"),
    ("pyproject.toml", "python"),
    ("setup.py", "python"),
    ("Makefile", "make"),
]

DEFAULTS = {
    "ports_dir": DEFAULT_PORTS_DIR,
    "release": 1,
    "build_system": "auto",
    "build_args": "",
    "srcdir": None,  # None = detect / use $name-$version
    "remove": [],
    "strip_docs": False,
    "description": "",
    "url": "",
    "maintainer": "",
    "depends": [],
}

SAMPLE_MANIFEST = f'''\
# Package list. Run ./gen_pkgfile.py with no arguments to generate all of them.
# Each [name] table becomes {DEFAULT_PORTS_DIR}/name/PkgFile.

# Defaults applied to every package (each package can override them).
[defaults]
ports_dir    = "{DEFAULT_PORTS_DIR}"
release      = 1
build_system = "auto"      # auto | autotools | cmake | meson | make | python | custom
strip_docs   = true        # removes usr/share/info and usr/share/locale
# maintainer = "Your Name <you@example.com>"

[hello]
version = "2.12.1"
source  = ["https://ftpmirror.gnu.org/gnu/hello/hello-2.12.1.tar.gz"]

[zlib]
version      = "1.3.1"
source       = "https://zlib.net/zlib-1.3.1.tar.gz"
build_system = "cmake"
build_args   = "-DBUILD_SHARED_LIBS=ON"
remove       = ["usr/share/man"]
'''


# ---------------------------------------------------------------- helpers ---

def parametrize(text: str, name: str, version: str) -> str:
    return text.replace(version, "$version").replace(name, "$name")


def parametrize_url(url: str, name: str, version: str) -> str:
    """Replace version and name with $version/$name, in the URL path only."""
    parts = urlsplit(url)
    return urlunsplit(parts._replace(path=parametrize(parts.path, name, version)))


def as_list(value) -> list:
    if value is None or value == "":
        return []
    return [value] if isinstance(value, str) else list(value)


def check_shell_syntax(content: str, name: str) -> bool:
    """Validate the generated PkgFile with `bash -n` (no execution)."""
    bash = shutil.which("bash")
    if bash is None:
        return True
    result = subprocess.run([bash, "-n"], input=content, text=True,
                            capture_output=True)
    if result.returncode != 0:
        print(f"  error [{name}]: generated PkgFile is not valid shell:\n"
              f"{result.stderr.strip()}", file=sys.stderr)
        return False
    return True


# -------------------------------------------------------- auto-detection ---

def detect_build_system(url: str, name: str, version: str):
    """Download the tarball and inspect it. Returns (build_system, srcdir)."""
    with tempfile.TemporaryDirectory() as tmp:
        path, _ = urllib.request.urlretrieve(url, Path(tmp) / "src")
        with tarfile.open(path) as tar:
            names = [n.removeprefix("./") for n in tar.getnames()]
    names = [n for n in names if n and n != "."]

    firsts = {n.split("/")[0] for n in names}
    if len(firsts) == 1 and any("/" in n for n in names):
        top = firsts.pop()
        root_files = {n[len(top) + 1:] for n in names if n.startswith(top + "/")}
        srcdir = parametrize(top, name, version)
    else:  # flat tarball, no top-level directory
        root_files = set(names)
        srcdir = "."

    for filename, system in DETECTION_RULES:
        if filename in root_files:
            return system, srcdir
    return None, srcdir


def resolve_build(spec: dict) -> dict:
    """Resolve build_system 'auto' and srcdir. Returns a copy of the spec."""
    spec = dict(spec)
    if spec["build_system"] == "auto":
        system, srcdir = None, None
        try:
            system, srcdir = detect_build_system(
                spec["source"][0], spec["name"], spec["version"])
        except Exception as exc:
            print(f"  warning [{spec['name']}]: detection failed ({exc}); "
                  "falling back to autotools", file=sys.stderr)
        if system is None and srcdir is not None:
            print(f"  warning [{spec['name']}]: build system not recognized; "
                  "falling back to autotools", file=sys.stderr)
        spec["build_system"] = system or "autotools"
        if spec["srcdir"] is None:
            spec["srcdir"] = srcdir
        print(f"  [{spec['name']}] build system: {spec['build_system']}")
    if spec["srcdir"] is None:
        spec["srcdir"] = "$name-$version"
    return spec


# ---------------------------------------------------------------- render ---

def build_function(spec: dict) -> str:
    extra = f" {spec['build_args']}" if spec["build_args"] else ""
    body = BUILD_TEMPLATES[spec["build_system"]].format(
        srcdir=spec["srcdir"], args=extra
    )
    remove = list(spec["remove"])
    if spec["strip_docs"]:
        remove = STRIP_DOCS_PATHS + remove
    if remove:
        paths = " ".join(f"$PKG/{p.lstrip('/')}" for p in remove)
        body += f"\n    rm -rf {paths}"
    return f"build(){{\n{body}\n}}"


def render(spec: dict) -> str:
    name, version = spec["name"], spec["version"]
    sources = [
        parametrize_url(s, name, version)
        if s.startswith(("http://", "https://", "ftp://")) else s
        for s in spec["source"]
    ]

    header = []
    if spec["description"]:
        header.append(f"# Description: {spec['description']}")
    if spec["url"]:
        header.append(f"# URL: {spec['url']}")
    if spec["maintainer"]:
        header.append(f"# Maintainer: {spec['maintainer']}")
    if spec["depends"]:
        header.append(f"# Depends on: {' '.join(spec['depends'])}")
    if header:
        header.append("")

    lines = header + [
        f"name={name}",
        f"version={version}",
        f"release={spec['release']}",
        f"source=({' '.join(sources)})",
        "",
        build_function(spec),
        "",
    ]
    return "\n".join(lines)


def write_pkgfile(spec: dict, force: bool, to_stdout: bool) -> str:
    """Returns 'ok', 'skipped' or 'error'."""
    spec = resolve_build(spec)
    content = render(spec)

    if not check_shell_syntax(content, spec["name"]):
        return "error"

    if to_stdout:
        print(content)
        return "ok"

    outdir = Path(spec["ports_dir"]) / spec["name"]
    target = outdir / "PkgFile"
    if target.exists() and not force:
        print(f"  skipped {target} (already exists; use --force)")
        return "skipped"
    try:
        outdir.mkdir(parents=True, exist_ok=True)
        target.write_text(content)
    except PermissionError:
        print(f"  error: permission denied writing to {outdir} (try sudo?)",
              file=sys.stderr)
        return "error"
    print(f"  generated {target}")
    return "ok"


# -------------------------------------------------------------- manifest ---

def make_spec(raw: dict, defaults: dict) -> dict:
    spec = {**DEFAULTS, **defaults, **raw}
    spec["source"] = as_list(spec.get("source"))
    spec["remove"] = as_list(spec["remove"])
    spec["depends"] = as_list(spec["depends"])
    missing = [k for k in ("name", "version", "source") if not spec.get(k)]
    if missing:
        raise ValueError(f"missing required fields: {', '.join(missing)}")
    if spec["build_system"] not in (*BUILD_TEMPLATES, "auto"):
        raise ValueError(f"invalid build_system: {spec['build_system']}")
    spec["version"] = str(spec["version"])
    return spec


def find_manifest(explicit):
    if explicit:
        return Path(explicit)
    for base in (Path.cwd(), Path(__file__).resolve().parent):
        candidate = base / MANIFEST_NAME
        if candidate.exists():
            return candidate
    return None


def load_manifest(explicit):
    if tomllib is None:
        sys.exit("error: Python 3.11+ is required (or run 'pip install tomli')")

    path = find_manifest(explicit)
    if path is None:
        sample = Path.cwd() / MANIFEST_NAME
        sample.write_text(SAMPLE_MANIFEST)
        sys.exit(f"No {MANIFEST_NAME} found. Created a sample at {sample}.\n"
                 "Edit the package list and run the script again.")
    if not path.exists():
        sys.exit(f"error: manifest {path} not found")

    with path.open("rb") as fh:
        data = tomllib.load(fh)
    defaults = data.pop("defaults", {})
    print(f"Manifest: {path} ({len(data)} package(s))")

    specs = []
    for name, raw in data.items():
        try:
            specs.append(make_spec({"name": name, **raw}, defaults))
        except ValueError as exc:
            sys.exit(f"error in package [{name}]: {exc}")
    return specs


# ------------------------------------------------------------------- CLI ---

def parse_args():
    p = argparse.ArgumentParser(
        description="Generate PkgFiles. With no arguments, processes packages.toml."
    )
    p.add_argument("name", nargs="?", help="package name (single-package mode)")
    p.add_argument("version", nargs="?", help="package version (single-package mode)")
    p.add_argument("-m", "--manifest",
                   help=f"manifest path (default: ./{MANIFEST_NAME})")
    p.add_argument("-s", "--source", action="append", default=[],
                   help="source URL/file (single-package mode; repeatable)")
    p.add_argument("-r", "--release", type=int, default=DEFAULTS["release"])
    p.add_argument("-b", "--build-system", default="auto",
                   choices=[*BUILD_TEMPLATES, "auto"],
                   help="build() template (default: auto)")
    p.add_argument("--build-args", default="")
    p.add_argument("--srcdir", default=None)
    p.add_argument("--remove", action="append", default=[], metavar="PATH",
                   help="path (relative to $PKG) to remove after install")
    p.add_argument("--strip-docs", action="store_true",
                   help="remove usr/share/info and usr/share/locale")
    p.add_argument("--description", default="")
    p.add_argument("--url", default="")
    p.add_argument("--maintainer", default="")
    p.add_argument("--depends", nargs="+", default=[])
    p.add_argument("-p", "--ports-dir", default=DEFAULT_PORTS_DIR)
    p.add_argument("-f", "--force", action="store_true",
                   help="overwrite existing PkgFiles")
    p.add_argument("--stdout", action="store_true", help="print instead of writing")
    return p.parse_args()


def main():
    args = parse_args()

    if args.name:
        if not args.version or not args.source:
            sys.exit("error: single-package mode needs NAME VERSION and at least one -s")
        specs = [make_spec({
            "name": args.name, "version": args.version, "source": args.source,
            "release": args.release, "build_system": args.build_system,
            "build_args": args.build_args, "srcdir": args.srcdir,
            "remove": args.remove, "strip_docs": args.strip_docs,
            "description": args.description, "url": args.url,
            "maintainer": args.maintainer, "depends": args.depends,
            "ports_dir": args.ports_dir,
        }, {})]
    else:
        specs = load_manifest(args.manifest)

    results = {"ok": 0, "skipped": 0, "error": 0}
    for spec in specs:
        results[write_pkgfile(spec, args.force, args.stdout)] += 1

    print(f"\nSummary: {results['ok']} generated, {results['skipped']} skipped, "
          f"{results['error']} failed")
    sys.exit(1 if results["error"] else 0)


if __name__ == "__main__":
    main()
