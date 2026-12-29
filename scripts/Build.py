import argparse
from pathlib import Path
import subprocess
import sys

from Publish import publish as publish_build


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Build the application for Linux.")
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--debug", action="store_true", help="Build using the linux-debug preset.")
    group.add_argument("--release", action="store_true", help="Build using the linux-release preset.")
    parser.add_argument("--publish", action="store_true", help="Package the build output after building.")
    return parser.parse_args()


def run(cmd: list[str], cwd: Path) -> None:
    print(f"+ {' '.join(cmd)}", flush=True)
    subprocess.run(cmd, cwd=cwd, check=True)


def main() -> int:
    args = parse_args()
    preset = "linux-debug" if args.debug else "linux-release"
    root = Path(__file__).resolve().parent.parent
    build_dir = root / "out" / "build" / preset

    try:
        run(["cmake", "--preset", preset], root)
        run(["cmake", "--build", "--preset", preset], root)
    except subprocess.CalledProcessError as exc:
        print(f"Build failed with exit code {exc.returncode}: {exc.cmd}", file=sys.stderr)
        return exc.returncode
    except OSError as exc:
        print(f"Could not run the build: {exc}", file=sys.stderr)
        return 1

    if args.publish:
        try:
            archive = publish_build(build_dir, root / "out" / "publish")
        except (OSError, RuntimeError, ValueError) as exc:
            print(f"Publish failed: {exc}", file=sys.stderr)
            return 1
        print(f"Done! Output is in {archive}")
    else:
        print(f"Built {preset} in {build_dir}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
