# Alweice-ML

A Windows desktop app for labeling images, written in Rust with GPUI. Work in progress: you can open a folder and look through its images, but not label them yet.

## Run it

Install [Rust](https://rustup.rs), then run this in the folder of the repo:

```
cargo run --release -p ml-app
```

## Look through a folder

1. Press `Ctrl+O` and choose a folder with images.
2. Choose a mode, the kind of labeling you want to do. The app suggests one that suits the files in the folder. Press **確定** (OK).
3. Press `→` and `←` to move between the images.

The next time you start the app, it opens the same folder at the same image.

## Working on the code

See [AGENTS.md](AGENTS.md).

## License

[MIT](LICENSE)
