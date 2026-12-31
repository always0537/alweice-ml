# Working in this repo

Alweice-ML is a Windows desktop app for labeling images, written in Rust with GPUI.

## Layout

| Path | What it is |
| :--- | :--- |
| `crates/ml-files/` | Scans folders for images, moves an image and its label to `.deleted` and back, packs a folder into a zip file, and reads and writes text files, the position, the class settings, the time spent on a folder, the app state and the settings of the app |
| `crates/ml-image/` | Decodes and scales images; does not schedule work or draw |
| `crates/ml-label/` | Reads and writes the text formats of label files, and calculates where boxes go; does not touch files itself |
| `crates/ml-session/` | Keeps the open folder, its mode and the current image, and decides when to save them; keeps which images are listed, switches to the trash of the folder and back, and counts the time spent; keeps the label of every image and undoes edits, saves label files in the background and keeps what fails; does not depend on GPUI |
| `crates/ml-update/` | Looks for a newer version, downloads its installer, checks that we signed it and starts it; does not decide when, and draws nothing; the tool that makes a release uses its format of the signature |
| `crates/ml-ui/` | Draws the user interface with GPUI, except for the zoom and pan math in `src/view.rs`; lets a mode put a tool on the canvas (`Tool`) and reads the labels of a folder in the background (`Labels`); has the dialogs (`dialog`) and the explanation of locked images (`LockedPanel`) that modes share; moves images to `.deleted` and back, shows the deleted images of a folder, packs the folder into a zip file in the background, waits for the labels before a filter looks at them (`Filter`), and tells when the user is working, for the time spent; has the colors of the classes (`colors`), adds up the labels of a folder (`Totals`) and shows its statistics (`statistics`); knows the language of the app (`language`), which every text on the screen follows; keeps the keys that the user chose (`keys`), and has the dialog with the settings of the app; tells about a newer version, downloads it and, once everything is saved, starts its installer (`main_view/updating`), but is told where updates come from (`Updates`) |
| `crates/ml-box-ui/` | Draws boxes on the canvas, lists them in the right panel, and turns the mouse and the keys into edits of them; lets the user choose, add and set up their classes. For every mode whose labels are boxes; does not know the modes |
| `crates/ml-mode-attr/` | The mode that picks attributes for a whole image |
| `crates/ml-mode-char/` | The mode that draws a box around each character of a license plate |
| `crates/ml-mode-box/` | The mode that draws boxes around objects and gives each a class |
| `crates/ml-app/` | The program: lists the modes, decides where the state and settings files are and where updates come from, tells whether another window of the app is open and opens its own |
| `xtask/` | The checks behind `cargo xtask`, such as the one that every text is in both languages, and the commands that build the installer with the licenses of the packages in the app, check a release and sign it |
| `installer/` | The Inno Setup script of the installer, its test, and `test-app/`, a small program that stands in for the app in that test; with the feature `update` it can update itself, from the `update-server` next to it |
| `.github/workflows/ci.yml` | Runs the same checks: on pull requests for the crates that they can affect; for every crate on `main`, for a release and on pull requests from a branch that starts with `prd/` |
| `.github/workflows/installer.yml` | Builds the installer and runs `installer/test.ps1` on pull requests that change the installer, the updater or the build settings, and for every release |
| `.github/workflows/release.yml` | Tests, builds and signs a version when its tag is pushed, and stops at a draft |
| `.github/release-notes.md` | The text on the download page of every version, in English and Chinese |
| `docs/release.md` | How the maintainer sets up and makes a release |
| `REVIEW_RULE.md` | What a review checks in this repo |

Add a row when you add a crate.

## Adding a mode

1. Add a `crates/ml-mode-<id>/` crate that implements `Mode` and `ModeView`. `ModeView::start` returns the `Work` for one folder, which holds all the state of the mode; it is called again for each folder and each change of the mode. The app state stores the id, so it can never change. `ModeView::commands` and `ModeView::fixed_keys` tell which keys do something in the mode, for the settings; the mode asks `Keys` which key belongs to a command, and never compares with a key that the user can change. The name, the description and the reasons in `Fit` need both languages, like every text (rule 6).
2. In `xtask/src/layers.rs`, add a row for the crate and allow `ml-app` to depend on it. In `xtask/src/modes.rs`, add the id to `MODE_IDS`.
3. Add the mode to the list in `crates/ml-app/src/lib.rs`. The app suggests the first mode in the list that fits the folder.

## Checks

Install the test runner once; `rust-toolchain.toml` takes care of the rest:

```
cargo install cargo-nextest --version 0.9.154 --locked
```

Run the checks before you open a pull request. CI runs the same command:

```
cargo xtask ci
```

It stops at the first step that fails. It only runs Clippy and the tests for the crates that your changes since `origin/main` can affect, uncommitted ones included, and its first line tells which and why. To run them for every crate, add `--all`. To run the tests of one crate, use `cargo nextest run -p <crate>`.

To build the installer, give `cargo xtask installer` the program and its version. It downloads the Inno Setup compiler the first time and prints where the installer is:

```
cargo build --release -p ml-app
cargo xtask installer target/release/alweice-ml.exe <version>
```

**Do not run `installer/test.ps1` on your own computer.** It installs and removes the app and changes the registry; it is made for a GitHub runner.

## Where tests go

Every change tests the crates it touches, the crates that use them, and always `ml-app` and `xtask`. To keep that small:

- **Test a behavior in the crate that has it.** A UI test opens only the part of that crate and puts a stand-in in place of the others, like `fake_mode.rs` in the tests of `ml-ui`.
- **Write a unit test when it can see the behavior.** A test of one part of the UI with stand-ins for the others is one too. A larger test connects several real parts. It is only for a serious problem, for the one normal run from start to end that each main feature keeps, or, in `ml-app`, for whether the parts are connected. Serious problems are:
  - **Data loss:** labels, images or settings are lost, damaged or saved to the wrong place, or a zip file misses some.
  - **Security:** the app installs or runs something that we did not sign, writes outside the folders it should use, or gives away the user's data or a key.
  - **No way back:** the app does not start, or a failed update leaves no working version.
  - **Without asking:** the app deletes, overwrites or updates something that the user did not agree to, or cannot be stopped.
- **`ml-app` only tests that the parts are connected,** because its tests run for every change. The details of a mode belong in the crate of that mode.
- **Keep the shared crates small:** `ml-files`, `ml-label`, `ml-session`, `ml-ui` and `ml-box-ui`. Add something there only if it is the job of that crate in the table above, or if several crates need it. The rest stays in the crate that needs it.
- **In `crates/`, only `ml-app` may read files outside its own crate.** Otherwise a change to such a file would not run the test that reads it. A test in `xtask` checks `include_str!`, `include_bytes!` and `#[path]`.

`xtask/src/select.rs` decides what to test. A change to a `Cargo.toml`, to `Cargo.lock`, to the toolchain or to the selection itself tests everything, and so does a file it does not know.

Always testing `ml-app` and `xtask` together also gives the packages from outside the same features as a build of the whole workspace, so CI can use the cache from `main`.

A plan with several pull requests collects them in a branch like `prd/08`. The pull request that brings that branch into `main` tests everything.

If the checks fail on `main`, fix that before you merge anything else.

## Licenses of packages

The installer brings a list of the packages in the app with the texts of their licenses, and **About** in the settings opens it. `cargo xtask installer` makes the list, so nobody has to keep it. `cargo xtask check-licenses` fails when a new package has a license that `ALLOWED` in `xtask/src/licenses.rs` does not have, or comes without its text:

- **The license is not allowed yet:** read it first. Add it only if it lets us release the app under the MIT license.
- **The text is missing:** copy it from the repository of the package into `xtask/licenses/`, and add the package to `MISSING`.

The check only knows packages. Something else in the app, like its font, goes into `describe` in the same file by hand.

## Releasing

A release starts with a version tag. Only the maintainer makes one: see [docs/release.md](docs/release.md).

## The icon

`crates/ml-app/assets/icon.ico` is the logo in every size that Windows asks for. `xtask/src/icon.rs` draws it: the white logo in `crates/ml-ui/assets/alweice-mark-white.svg` on a teal square. After a change to either file, draw it again and commit the new file:

```
cargo xtask icon
```

The build uses the file as it is, so you can also replace it with your own icon. Store every size in it as PNG; a test in `xtask` lists the sizes it needs and checks that the corners are transparent.

## Rules

1. Crates may only depend on each other as the table in `xtask/src/layers.rs` allows. `cargo xtask check-layers` checks this.
2. Depend on `gpui-kit` only, never on `gpui` directly. `gpui-kit` pins the `gpui` version it works with.
3. Put a test at the lowest level that can see the behavior: `tests.rs` next to the module for unit tests, `crates/<crate>/tests/` for tests that need a temporary folder or a UI without a window. See [Where tests go](#where-tests-go) for which crate. Do not write speed tests.
4. Tests generate the images they need; do not commit image files. Tests never touch the real `%APPDATA%\Alweice-ML`.
5. This repo is public. Keep out any company's name, logo, data, e-mail addresses or internal paths.
6. Write docs, comments and commit messages in English. Write on-screen text in Traditional Chinese and in English, side by side, with `text` or `text_format!` of `ml-ui`; `cargo xtask check-texts` checks this. Make the text while drawing and do not keep it, or it stays the same when the language changes. The one exception to English docs is `.github/release-notes.md`, which also has a part in Chinese for the people who install the app. Commit titles are imperative and at most 72 characters.
7. Do not set `panic = "abort"` in any profile. Image decoding relies on catching panics.
8. The mode ids `box`, `char` and `attr` may only appear as strings in `ml-mode-*`, `ml-app` and tests. `cargo xtask check-modes` checks this.
9. Pin every action in a workflow to a full commit, with its version in a comment. A test in `xtask` checks this.
10. Write no comments. When code needs explaining, change the code: a better name, a smaller function, a test. Never excuse bad code in a comment. Only these may stay, in one line if possible:
    - a limit from outside (Windows, GPUI, a package, a file format, another tool) that the code cannot show and someone would break without knowing it, `SAFETY` included;
    - where ported code comes from and how it differs;
    - doc comments that the program itself shows.

    Reasons for our own choices go in the commit message.
