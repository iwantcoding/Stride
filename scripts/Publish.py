import os
from pathlib import Path
import subprocess
import sys
import zipfile
import zlib


def _read_product_name(build_dir: Path) -> str:
    cache_file = build_dir / "CMakeCache.txt"
    if not cache_file.is_file():
        raise FileNotFoundError(f"Missing CMake cache: {cache_file}")

    cache_values: dict[str, str] = {}
    for line in cache_file.read_text(encoding="utf-8").splitlines():
        if line.startswith(("//", "#")) or "=" not in line:
            continue
        key_and_type, value = line.split("=", 1)
        key, separator, _ = key_and_type.partition(":")
        if separator:
            cache_values[key] = value

    product_name = cache_values.get("APP_PRODUCT_NAME") or cache_values.get("CMAKE_PROJECT_NAME")
    if not product_name:
        raise RuntimeError(f"Could not find the application name in {cache_file}")
    if (
        product_name in {".", ".."}
        or "/" in product_name
        or "\\" in product_name
        or "\0" in product_name
    ):
        raise ValueError(f"Invalid application name in CMake cache: {product_name!r}")
    return product_name


def _check_dynamic_dependencies(binary: Path, build_dir: Path) -> tuple[set[str], set[Path]]:
    result = subprocess.run(
        ["ldd", str(binary)],
        check=False,
        capture_output=True,
        text=True,
    )
    output = result.stdout + result.stderr
    if result.returncode != 0:
        raise RuntimeError(f"Could not inspect dependencies for {binary}:\n{output.strip()}")

    missing = [line.strip() for line in output.splitlines() if "not found" in line]
    if missing:
        raise RuntimeError(
            f"Unresolved runtime dependencies for {binary}:\n" + "\n".join(missing)
        )

    external_dependencies: set[str] = set()
    local_dependencies: set[Path] = set()
    build_root = build_dir.resolve()
    for line in output.splitlines():
        parts = line.split()
        if len(parts) >= 3 and parts[1] == "=>" and parts[2].startswith("/"):
            dependency_name = parts[0]
            dependency_path = Path(parts[2])
        elif parts and parts[0].startswith("/"):
            dependency_path = Path(parts[0])
            dependency_name = dependency_path.name
        else:
            continue

        resolved_path = dependency_path.resolve()
        if resolved_path.is_relative_to(build_root):
            local_dependencies.add(resolved_path)
        else:
            external_dependencies.add(dependency_name)

    return external_dependencies, local_dependencies


def publish(build_dir: Path, publish_dir: Path) -> Path:
    build_dir = build_dir.resolve()
    product_name = _read_product_name(build_dir)

    required_files = [
        build_dir / product_name,
        build_dir / "cordial-run",
        build_dir / "release.json",
    ]
    for path in required_files:
        if not path.is_file():
            raise FileNotFoundError(f"Missing runtime file: {path}")
        if not path.resolve().is_relative_to(build_dir):
            raise RuntimeError(f"Runtime file is outside the build output: {path}")

    runtime_resources = build_dir / "resources"
    if not runtime_resources.is_dir():
        raise FileNotFoundError(f"Missing runtime resources: {runtime_resources}")
    resource_files = []
    for path in sorted(runtime_resources.rglob("*")):
        if path.is_symlink():
            if not path.exists():
                raise FileNotFoundError(f"Broken runtime resource link: {path}")
            if not path.resolve().is_relative_to(build_dir):
                raise RuntimeError(f"Runtime resource is outside the build output: {path}")
        if path.is_file():
            resource_files.append(path)
    if not resource_files:
        raise RuntimeError(f"No runtime resource files found in {runtime_resources}")

    shared_libraries = []
    for path in sorted(build_dir.iterdir()):
        if not (path.name.endswith(".so") or ".so." in path.name):
            continue
        if not path.is_file():
            raise FileNotFoundError(f"Invalid runtime shared library: {path}")
        if not path.resolve().is_relative_to(build_dir):
            raise RuntimeError(f"Runtime shared library is outside the build output: {path}")
        shared_libraries.append(path)
    if not shared_libraries:
        raise RuntimeError(f"No runtime shared libraries found in {build_dir}")

    package_files = list(dict.fromkeys([*required_files, *shared_libraries, *resource_files]))
    external_dependencies: set[str] = set()
    local_dependencies: set[Path] = set()
    for path in [*required_files[:2], *shared_libraries]:
        external, local = _check_dynamic_dependencies(path, build_dir)
        external_dependencies.update(external)
        local_dependencies.update(local)

    for path in local_dependencies:
        if not path.is_file():
            raise FileNotFoundError(f"Missing bundled shared library: {path}")
        if not path.resolve().is_relative_to(build_dir):
            raise RuntimeError(f"Bundled shared library is outside the build output: {path}")
        if path not in package_files:
            package_files.append(path)

    publish_dir.mkdir(parents=True, exist_ok=True)
    archive = publish_dir / f"{product_name}.zip"
    temporary_archive = publish_dir / f".{product_name}.zip.tmp"

    try:
        with zipfile.ZipFile(
            temporary_archive,
            mode="w",
            compression=zipfile.ZIP_DEFLATED,
            compresslevel=9,
        ) as package:
            for path in package_files:
                package.write(path, arcname=path.relative_to(build_dir))
            if external_dependencies:
                dependency_report = (
                    "System shared libraries resolved on the build machine but not bundled:\n"
                    + "\n".join(sorted(external_dependencies))
                    + "\n"
                )
                package.writestr("RUNTIME-DEPENDENCIES.txt", dependency_report)
        os.replace(temporary_archive, archive)
    except (OSError, zipfile.LargeZipFile, zlib.error) as exc:
        raise RuntimeError(f"Could not create package {archive}: {exc}") from exc
    finally:
        try:
            temporary_archive.unlink()
        except FileNotFoundError:
            pass

    if external_dependencies:
        print(
            f"System shared libraries not bundled ({len(external_dependencies)}); "
            "see RUNTIME-DEPENDENCIES.txt in the archive.",
            file=sys.stderr,
        )

    return archive


if __name__ == "__main__":
    print("Publish.py is a build helper; use Build.py with --publish.", file=sys.stderr)
    raise SystemExit(2)
