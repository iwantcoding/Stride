import argparse
from pathlib import Path
import subprocess
import sys


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Build Stride for Linux.")
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--debug", action="store_true", help="Build using the linux-debug preset.")
    group.add_argument("--release", action="store_true", help="Build using the linux-release preset.")
    return parser.parse_args()


def run(cmd: list[str], cwd: Path) -> None:
    print(f"+ {' '.join(cmd)}", flush=True)
    subprocess.run(cmd, cwd=cwd, check=True)


def main() -> int:
    args = parse_args()
    preset = "linux-debug" if args.debug else "linux-release"
    root = Path(__file__).resolve().parent.parent

    try:
        run(["cmake", "--preset", preset], root)
        run(["cmake", "--build", "--preset", preset], root)
    except subprocess.CalledProcessError as exc:
        return exc.returncode

    print(f"Built {preset} in {root / 'out' / 'build' / preset}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
