# DevStats

A fast command-line tool for analyzing Git repository statistics, built in Rust.

## Demo

![CLI Demo](demo.png)

## Features

- Commit history analysis (total commits, contributors, timeline)
- Codebase metrics (file counts, lines of code, language breakdown)
- Colored terminal output
- Fast execution with Rust's performance

## Installation

```bash
cargo install --path .
```

## Usage

```bash
# Analyze current directory
devstats

# Analyze specific repository
devstats /path/to/repo
```

## Tech Stack

- Rust
- clap (CLI parsing)
- colored (terminal colors)
- walkdir (file system traversal)

## Why This Project?

As Scrum Master for one of my courses, I wanted a tool to monitor my team's
contributions. Since Rust is a popular language in systems programming,
building this project helped me learn Rust's ownership model, error handling,
and systems programming concepts.

## Author

Rima Nafougui - [GitHub](https://github.com/Mercuryy200)
