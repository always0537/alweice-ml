# Alweice-ML

A Windows desktop app for labeling images, written in Rust with GPUI. Work in progress, but every mode can already label images.

## Install

1. Download the file that ends in `-setup.exe` from [Releases](https://github.com/always0537/alweice-ml/releases) and open it.
2. If Windows says **Windows protected your PC**, select **More info**, then **Run anyway**. It says so because the app has no code signing certificate.

If **Smart App Control** blocks the app, it cannot be installed on that computer: Windows has no way to allow a single app.

The download page also explains this in Chinese.

## Run it from the source code

Install [Rust](https://rustup.rs), then run this in the folder of the repo:

```
cargo run --release -p ml-app
```

## Look through a folder

1. Press `Ctrl+O` and choose a folder with images.
2. Choose a mode, the kind of labeling you want to do. The app suggests one that suits the files in the folder. Press **確定** (OK).
3. Press `→` and `←` to move between the images.

The next time you start the app, it opens the same folder at the same image.

To use the app in English, press the gear at the top right (設定) and choose **English**.

## Working on the code

See [AGENTS.md](AGENTS.md).

## License

[MIT](LICENSE). The app also contains open-source packages with their own licenses. An installed app lists them under **About** in the settings.
