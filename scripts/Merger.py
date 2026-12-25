"""Merges Waffle modules into one Lua/Luau script for a given target"""

from __future__ import annotations

import argparse
import re
import sys
from dataclasses import dataclass
from graphlib import CycleError, TopologicalSorter
from pathlib import Path


moduleNamePattern = r"[A-Za-z_][A-Za-z0-9_]*"
moduleIdPattern = rf"@{moduleNamePattern}(?:\.{moduleNamePattern})*"
directivePattern = re.compile(rf"--require[ \t]+({moduleIdPattern})[ \t]*")
directiveStartPattern = re.compile(r"--require\b")
runtimeSuffixes = {".lua", ".luau"}


class MergeError(Exception):
    """Invalid runtime operation"""


@dataclass(frozen=True)
class RuntimeModule:
    moduleId: str
    path: Path
    source: str
    dependencies: tuple[str, ...]


def FindLongBracketLevel(source: str, position: int) -> int | None:
    if position >= len(source) or source[position] != "[":
        return None

    cursor = position + 1
    while cursor < len(source) and source[cursor] == "=":
        cursor += 1

    if cursor < len(source) and source[cursor] == "[":
        return cursor - position - 1
    return None


def SkipLongBracket(
    source: str, position: int, level: int, lineStart: int
) -> tuple[int, int]:
    closing = "]" + ("=" * level) + "]"
    cursor = position
    while cursor < len(source):
        if source.startswith(closing, cursor):
            return cursor + len(closing), lineStart
        if source[cursor] == "\n":
            lineStart = cursor + 1
        cursor += 1
    return len(source), lineStart


def SkipQuotedString(
    source: str, position: int, lineStart: int
) -> tuple[int, int]:
    quote = source[position]
    cursor = position + 1
    while cursor < len(source):
        character = source[cursor]
        if character == "\\":
            cursor += 1
            if cursor < len(source):
                if source[cursor] == "\n":
                    lineStart = cursor + 1
                cursor += 1
        elif character == quote:
            return cursor + 1, lineStart
        else:
            if character == "\n":
                lineStart = cursor + 1
            cursor += 1
    return len(source), lineStart


def SkipInterpolatedString(
    source: str, position: int, lineStart: int
) -> tuple[int, int]:
    states: list[tuple[str, int]] = [("string", 0)]
    cursor = position + 1

    while cursor < len(source):
        mode, braceDepth = states[-1]
        character = source[cursor]

        if mode == "string":
            if character == "`":
                states.pop()
                cursor += 1
                if not states:
                    return cursor, lineStart
            elif character == "\\":
                if source.startswith("\\u{", cursor):
                    closingBrace = source.find("}", cursor + 3)
                    cursor = len(source) if closingBrace == -1 else closingBrace + 1
                else:
                    cursor += 1
                    if cursor < len(source):
                        if source[cursor] == "\n":
                            lineStart = cursor + 1
                        cursor += 1
            elif character == "{":
                states[-1] = ("expression", 1)
                cursor += 1
            else:
                if character == "\n":
                    lineStart = cursor + 1
                cursor += 1
            continue

        if character in ("'", '"'):
            cursor, lineStart = SkipQuotedString(source, cursor, lineStart)
            continue

        if character == "[":
            level = FindLongBracketLevel(source, cursor)
            if level is not None:
                cursor, lineStart = SkipLongBracket(
                    source, cursor + level + 2, level, lineStart
                )
                continue

        if source.startswith("--", cursor):
            longLevel = FindLongBracketLevel(source, cursor + 2)
            if longLevel is not None:
                cursor, lineStart = SkipLongBracket(
                    source, cursor + longLevel + 4, longLevel, lineStart
                )
            else:
                lineEnd = source.find("\n", cursor)
                if lineEnd == -1:
                    return len(source), lineStart
                cursor = lineEnd
            continue

        if character == "`":
            states.append(("string", 0))
            cursor += 1
        elif character == "{":
            states[-1] = ("expression", braceDepth + 1)
            cursor += 1
        elif character == "}":
            states[-1] = ("string", 0) if braceDepth == 1 else ("expression", braceDepth - 1)
            cursor += 1
        else:
            if character == "\n":
                lineStart = cursor + 1
            cursor += 1

    return len(source), lineStart


def ExtractDirectives(
    source: str, modulePath: Path
) -> tuple[tuple[str, ...], str]:
    dependencies: list[str] = []
    directiveSpans: list[tuple[int, int]] = []
    cursor = 0
    lineStart = 0

    while cursor < len(source):
        character = source[cursor]

        if character == "\n":
            lineStart = cursor + 1
            cursor += 1
            continue

        if character in ("'", '"'):
            cursor, lineStart = SkipQuotedString(source, cursor, lineStart)
            continue

        if character == "`":
            cursor, lineStart = SkipInterpolatedString(source, cursor, lineStart)
            continue

        if character == "[":
            level = FindLongBracketLevel(source, cursor)
            if level is not None:
                cursor, lineStart = SkipLongBracket(
                    source, cursor + level + 2, level, lineStart
                )
                continue

        if source.startswith("--", cursor):
            commentStart = cursor
            longLevel = FindLongBracketLevel(source, cursor + 2)
            if longLevel is not None:
                cursor, lineStart = SkipLongBracket(
                    source, cursor + 2 + longLevel + 2, longLevel, lineStart
                )
                continue

            lineEnd = source.find("\n", commentStart)
            if lineEnd == -1:
                lineEnd = len(source)

            comment = source[commentStart:lineEnd]
            isStandalone = not source[lineStart:commentStart].strip()
            if isStandalone and directiveStartPattern.match(comment):
                match = directivePattern.fullmatch(comment)
                if match is None:
                    lineNumber = source.count("\n", 0, commentStart) + 1
                    raise MergeError(
                        f"{modulePath}:{lineNumber}: bad --require directive"
                    )

                dependencies.append(match.group(1))
                directiveSpans.append((lineStart, lineEnd))

            cursor = lineEnd
            continue

        cursor += 1

    cleanedParts: list[str] = []
    previousEnd = 0
    for lineStart, lineEnd in directiveSpans:
        cleanedParts.append(source[previousEnd:lineStart])
        if lineEnd < len(source) and source[lineEnd] == "\n":
            cleanedParts.append("\n")
            previousEnd = lineEnd + 1
        else:
            previousEnd = lineEnd
    cleanedParts.append(source[previousEnd:])

    return tuple(dict.fromkeys(dependencies)), "".join(cleanedParts)


def GetModuleId(runtimeRoot: Path, path: Path) -> str:
    relativePath = path.relative_to(runtimeRoot).with_suffix("")
    if any(re.fullmatch(moduleNamePattern, part) is None for part in relativePath.parts):
        raise MergeError(f"runtime module path contains an invalid module component: {path}")
    return "@" + ".".join(relativePath.parts)


def IsRelativeTo(path: Path, root: Path) -> bool:
    try:
        path.relative_to(root)
        return True
    except ValueError:
        return False


# prevent bad includes from outside runtime root
def FindSourceFiles(directory: Path, runtimeRoot: Path) -> list[Path]:
    if not directory.exists():
        return []
    if directory.is_symlink():
        raise MergeError(f"runtime module directory must not be a symlink: {directory}")
    if not directory.is_dir():
        raise MergeError(f"runtime module path is not a directory: {directory}")

    files: list[Path] = []
    for path in directory.rglob("*"):
        if path.suffix not in runtimeSuffixes:
            continue
        if path.is_symlink():
            raise MergeError(f"runtime module must not be a symlink: {path}")
        if not path.is_file():
            continue

        resolvedPath = path.resolve()
        if not IsRelativeTo(resolvedPath, runtimeRoot):
            raise MergeError(f"runtime module resolves outside runtime root: {path}")
        files.append(path)

    return files


def DiscoverModules(runtimeRoot: Path, target: str) -> dict[str, RuntimeModule]:
    if re.fullmatch(moduleNamePattern, target) is None:
        raise MergeError(f"invalid target name: {target!r}")
    if not runtimeRoot.is_dir():
        raise MergeError(f"runtime root is not a directory: {runtimeRoot}")

    coreDirectory = runtimeRoot / "Core"
    if not coreDirectory.is_dir():
        raise MergeError(f"runtime core directory does not exist: {coreDirectory}")

    adapterDirectory = runtimeRoot / "Adapters" / target
    sourcePaths = FindSourceFiles(coreDirectory, runtimeRoot)
    sourcePaths.extend(FindSourceFiles(adapterDirectory, runtimeRoot))
    sourcePaths.sort(key=lambda path: path.relative_to(runtimeRoot).as_posix())

    if not sourcePaths:
        raise MergeError(
            f"no .lua or .luau modules found for target {target!r} under {runtimeRoot}"
        )

    modules: dict[str, RuntimeModule] = {}
    foldedIds: dict[str, str] = {}
    for path in sourcePaths:
        moduleId = GetModuleId(runtimeRoot, path)
        previousId = foldedIds.get(moduleId.casefold())
        if previousId is not None:
            previousPath = modules[previousId].path
            raise MergeError(
                f"duplicate or case-colliding module IDs {previousId!r} "
                f"({previousPath}) and {moduleId!r} ({path})"
            )

        try:
            source = path.read_text(encoding="utf-8")
        except (OSError, UnicodeError) as error:
            raise MergeError(f"cannot read runtime module {path}: {error}") from error

        dependencies, cleanedSource = ExtractDirectives(source, path)
        modules[moduleId] = RuntimeModule(
            moduleId=moduleId,
            path=path,
            source=cleanedSource,
            dependencies=dependencies,
        )
        foldedIds[moduleId.casefold()] = moduleId

    for module in modules.values():
        for dependency in module.dependencies:
            if dependency not in modules:
                raise MergeError(
                    f"{module.path}: {module.moduleId} requires missing module "
                    f"{dependency}"
                )

    return modules


def GetDependencyOrder(modules: dict[str, RuntimeModule]) -> tuple[str, ...]:
    graph = {
        moduleId: tuple(sorted(modules[moduleId].dependencies))
        for moduleId in sorted(modules)
    }

    try:
        return tuple(TopologicalSorter(graph).static_order())
    except CycleError as error:
        cycle = error.args[1] if len(error.args) > 1 else ()
        cyclePath = " -> ".join(cycle) if cycle else "unknown cycle"
        raise MergeError(f"cyclic runtime dependencies: {cyclePath}") from None


def Assemble(modules: dict[str, RuntimeModule], order: tuple[str, ...]) -> str:
    output = [
        "-- Generated by Waffle runtime merger; do not edit.\n",
        "local WaffleRuntime = {}\n\n",
    ]

    for moduleId in order:
        module = modules[moduleId]
        output.extend(
            (
                f"-- BEGIN MODULE {moduleId}\n",
                "do\n",
            )
        )
        output.append(module.source)
        if not module.source.endswith("\n"):
            output.append("\n")
        output.extend(
            (
                "end\n",
                f"-- END MODULE {moduleId}\n",
                "\n",
            )
        )

    output.append("return WaffleRuntime\n")
    return "".join(output)


def MergeRuntime(runtimeRoot: Path, target: str, outputPath: Path) -> None:
    runtimeRoot = runtimeRoot.resolve()
    modules = DiscoverModules(runtimeRoot, target)
    order = GetDependencyOrder(modules)
    assembledSource = Assemble(modules, order)

    outputPath = outputPath.expanduser().resolve()
    if outputPath == runtimeRoot or IsRelativeTo(outputPath, runtimeRoot):
        raise MergeError("merged output must be outside the runtime source tree")

    try:
        outputPath.parent.mkdir(parents=True, exist_ok=True)
        outputPath.write_text(assembledSource, encoding="utf-8", newline="\n")
    except OSError as error:
        raise MergeError(f"cannot write merged output {outputPath}: {error}") from error


def ParseArguments() -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="Merge Waffle Lua/Luau runtime modules into one script."
    )
    parser.add_argument("--runtime-root", dest="runtimeRoot", type=Path, required=True)
    parser.add_argument("--target", required=True)
    parser.add_argument("--output", dest="outputPath", type=Path, required=True)
    return parser.parse_args()


def Main() -> int:
    arguments = ParseArguments()
    try:
        MergeRuntime(arguments.runtimeRoot, arguments.target, arguments.outputPath)
    except MergeError as error:
        print(f"runtime merge failed: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(Main())