# このフォークの導入と更新

CI は使わない。Mac と Windows には Release のバイナリを配り、Linux は各マシンで `master` をビルドする。

| 環境 | 方式 |
|---|---|
| macOS (Apple Silicon, Intel) | Release のバイナリ |
| Windows (x86_64, ARM64) | Release のバイナリ |
| Linux (x86_64, arm64) ほか | ソースからビルド |

## 初回の導入

macOS / Linux (`~/.local/bin/herdr` に入る):

```sh
curl -fsSL https://raw.githubusercontent.com/taketnt/herdr/master/scripts/fork/install.sh | sh
```

Windows (PowerShell):

```powershell
curl.exe -fsSL -o herdr-fork.ps1 https://raw.githubusercontent.com/taketnt/herdr/master/scripts/fork/install.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File .\herdr-fork.ps1
```

Linux でビルドに必要なもの:

- git、curl、`build-essential`
- Rust (`rustup`)
- Zig 0.16 (`~/.local/share/herdr/zig/zig` に展開するか、環境変数 `ZIG` で指定する)

## 更新

Herdr の外で `herdr update` を実行する。
Mac と Windows は最新の Release、Linux は `master` の新しいコミットを取り込むので、Release を作るまでは版がずれる。
起動中の Herdr は新しい版の有無を通知するだけで、取得はしない (`[update] version_check = false` で止まる)。

## Release の公開

Apple Silicon の Mac で行う。マージしただけでは Mac と Windows には配られない。

### 準備 (一度だけ)

- Rust、Xcode Command Line Tools、`gh` (このリポジトリに書き込めるアカウントでログイン)
- Zig 0.16 を `~/.local/share/herdr/zig/zig` に置く (または環境変数 `ZIG`)
- `cargo install cargo-xwin --locked`
- [Microsoft の SDK ライセンス](https://go.microsoft.com/fwlink/?LinkId=2086102) を読んで同意する。同意を `XWIN_ACCEPT_LICENSE=1` で示すと、SDK を `~/Library/Caches/cargo-xwin` に取得する

### 手順

1. 配る変更を PR で `master` にマージする。上流の取り込みも同じ。
2. 手元を `master` の先端にして、未コミットの変更がない状態にする。

   ```sh
   git switch master && git pull --ff-only
   ```

3. 公開する。

   ```sh
   XWIN_ACCEPT_LICENSE=1 sh scripts/fork/release.sh publish
   ```

4. 確認する。版が `<版>-fork.<master のコミット>` で、アセットが 4 つのバイナリ、`fork-release.json`、`LICENSE`、`LICENSE-BSD-3-Clause` であること。

   ```sh
   gh release view --repo taketnt/herdr
   herdr update    # Herdr の外で実行する
   ```

`publish` の代わりに `build` を指定すると、公開せずに `target/fork-release/` に作る。
`build` では `HERDR_FORK_TARGETS` で対象を絞れる (`macos macos-intel windows windows-arm`。macOS arm64 は常に作る)。

### 注意

- 版はコミットで決まる。公開済みのコミットは公開し直せないので、直すときは新しいコミットを作る。
- 問題のある Release を戻すときは、前の Release を最新にする: `gh release edit fork-<コミット> --repo taketnt/herdr --latest`
- Linux は Release ではなく `master` をビルドする。
- 上流の `just release` と `.github/workflows/release.yml` は使わない。`v*` と `preview-*` のタグは push しない (上流の workflow が動く)。

## 設定

| 環境変数 | 既定値 |
|---|---|
| `HERDR_FORK_MANIFEST_URL` | 最新 Release の `fork-release.json` |
| `HERDR_FORK_REPO` (Linux) | `https://github.com/taketnt/herdr` |
| `HERDR_FORK_BRANCH` (Linux) | `master` |
| `HERDR_FORK_SRC` (Linux) | `~/.local/share/herdr/fork-src` (更新のたびに上書きする) |
| `HERDR_INSTALL_DIR` | 初回導入の置き場所 |

`herdr --remote` の接続先への自動配布は使えない。接続先でも上の手順で導入する。
