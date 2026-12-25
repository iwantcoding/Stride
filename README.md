# Stride Executor

Welcome to Stride!! One of the first internal executors that I have ever made.
Up until now, I have only worked with external executors, and even with those I didn't get far.

This time, I'm taking a whole new approach: instead of trying to make a full product like everyone else, I'll make a base that people can fork/build upon.

Don't expect me to add lots of stuff to Stride. I'll add what I can and do regular updates (plus offset and Roblox version updates when they're required). Other than that, there's not gonna be lots of things.

## Building

Stride builds on Linux with CMake 3.25 or newer, Ninja, and G++

From the directory containing `CMakePresets.json`, configure and build the debug preset:
```sh
cmake --preset linux-debug
cmake --build --preset linux-debug
```
For a release build, configure and build the release preset:
```sh
cmake --preset linux-release
cmake --build --preset linux-release
```
or a more simple way:
```sh
python3 scripts/Build.py --debug
```
For a release build:
```sh
python3 scripts/Build.py --release
```

## Contributing

### LLM Policy

If you submit work authored or assisted by a LLM, you must manually verify that it is correct before submitting it. Otherwise, your commit will be rejected.

You can use LLMs throughout the codebase, but that does not excuse incompetence. You are required to understand the code you submit.

### Submitting Changes

1. Create an account on [GitHub](https://github.com).
2. Fork the repository and create a feature branch for your changes (`git checkout -b feature/my-change`).
3. Ensure your code conforms to modern C++20 standards and matches the existing codebase conventions.

## License

This project is licensed under the [Apache 2.0](LICENSE) - Copyright (C) 2026 iwantcoding