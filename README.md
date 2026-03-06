# Binary Puzzles

A port of [the original C-90 version](https://github.com/alec-kingsley/binary-puzzles) to Rust with
[ratatui](https://ratatui.rs/) for usage with [Terminal Games](https://terminalgames.net), now
complete with an interactive menu to select parts of the puzzle.

## Running

Download the CLI from the main [Terminal Games repository](https://github.com/terminal-games/terminal-games)
and rename it to `tgc`

Then build the project with
```sh
cargo build --target wasm32-wasip1 --release
```

and run with
```sh
./tgc ./target/wasm32-wasip1/release/rust-ratatui-template.wasm
```

## Debug Mode

`cargo run` will animate the creation of a binary puzzle and then exit.

