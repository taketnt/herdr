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

Apple Silicon の Mac で行う。`master` を push した状態で実行する。

```sh
XWIN_ACCEPT_LICENSE=1 sh scripts/fork/release.sh publish
```

`publish` の代わりに `build` を指定すると、公開せずに `target/fork-release/` に作る。
`HERDR_FORK_TARGETS` で対象を絞れる (`macos macos-intel windows windows-arm`。macOS arm64 は常に作る)。

必要なもの:

- Rust、Xcode Command Line Tools、Zig 0.16、`gh`
- `cargo install cargo-xwin --locked`
- Microsoft の SDK ライセンスへの同意 (`XWIN_ACCEPT_LICENSE=1`)。SDK は `~/Library/Caches/cargo-xwin` に取得する

## 設定

| 環境変数 | 既定値 |
|---|---|
| `HERDR_FORK_MANIFEST_URL` | 最新 Release の `fork-release.json` |
| `HERDR_FORK_REPO` (Linux) | `https://github.com/taketnt/herdr` |
| `HERDR_FORK_BRANCH` (Linux) | `master` |
| `HERDR_FORK_SRC` (Linux) | `~/.local/share/herdr/fork-src` (更新のたびに上書きする) |
| `HERDR_INSTALL_DIR` | 初回導入の置き場所 |

`herdr --remote` の接続先への自動配布は使えない。接続先でも上の手順で導入する。
