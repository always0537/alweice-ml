# Releasing a version

For the maintainer of this repo. A tag like `v1.2.3` starts the `Release` workflow. It tests the app, builds the installer, signs it and stops at a draft. You look at the draft and publish it.

## Set up once

Keep this order. The environment must exist before you push the first tag: otherwise GitHub creates one without protection.

1. Create the signing key. Choose a file **outside the repo**:

   ```
   cargo xtask release key <file>
   ```

   It prints one line that starts with `const PUBLIC_KEY`. Keep that line for step 6. The private key is only in the file.
2. Make an offline backup of the file, and never send it to anyone. If you lose it, the installed apps can no longer update themselves, and everyone has to install the next version by hand.
3. On GitHub, open **Settings** → **Environments** → **New environment**. Name it `release` and select **Configure environment**. Then:
   - Select **Required reviewers** and add yourself. Leave **Prevent self-review** off, or you cannot approve your own tags. Select **Save protection rules**.
   - Under **Deployment branches and tags**, choose **Selected branches and tags**. Select **Add deployment branch or tag rule**, choose the ref type **Tag**, enter `v*` and select **Add rule**.
4. On the same page, under **Environment secrets**, select **Add environment secret**. The name is `UPDATE_SIGNING_KEY`; the value is everything in the private key file, with its first and last line. Do not add it as a secret of the repository.
5. Open **Settings**, scroll down to **Releases** and select **Enable release immutability**. From then on, nobody can change the files or the tag of a version after it is published.
6. In `crates/ml-update/src/source.rs`, replace the line that starts with `const PUBLIC_KEY` with the one from step 1. Run `cargo fmt --all`, open a pull request and merge it.

The first time, [try it without publishing](#try-it-without-publishing).

## Make a release

1. Change `version` under `[workspace.package]` in `Cargo.toml`, and run `cargo check --workspace` to update `Cargo.lock`. Open a pull request with both files and merge it.
2. Get the newest `main` and check that it can be released:

   ```
   git switch main
   git pull
   cargo xtask release check v<version>
   ```

   No error means it can.
3. Push the tag:

   ```
   git tag v<version>
   git push origin v<version>
   ```

4. On GitHub, open **Actions** → **Release** and the run of your tag. After the tests, it waits for you. Select **Review deployments**, then `release`.

   Approve only a tag that you pushed yourself just now, and only if its commit is the one on `main` that you looked at. Then select **Approve and deploy**. In every other case, select **Reject**: anyone who can push to this repo can push a tag with a changed workflow that prints the private key, and your approval is the last thing that stops it.
5. When the run is green, open **Releases** and look at the draft. It has four files: the installer, `latest.json`, `SHA256SUMS` and `SHA256SUMS.sig`. Download the installer, install it on a computer and try the app.
6. Edit the draft and write what is new. Keep **Set as the latest release** on, because the app only looks at the latest version. Select **Publish release**.
7. Open <https://github.com/always0537/alweice-ml/releases/latest/download/latest.json>. It has the new version. On a computer with an older version, check for updates: the app finds the new one.

## Try it without publishing

Follow the steps above until you have looked at the draft. Only people who can write to this repo see a draft. Then delete the draft on GitHub, and the tag:

```
git push origin --delete v<version>
git tag -d v<version>
```

## When it fails

- **The network or GitHub had a problem:** select **Re-run all jobs**. The files of the draft are replaced.
- **The code has to change:** delete the draft and the tag as above, merge the fix, and push the tag again.

Only publish a draft whose run is green. A published version cannot be changed: release a new version instead.
