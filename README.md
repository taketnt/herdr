# herdr


<p align="center">
  <img src="assets/logo.png" alt="herdr" width="100" />
</p>

<p align="center">
  <a href="https://herdr.dev">herdr.dev</a> · <a href="#install">install</a> · <a href="https://herdr.dev/docs/quick-start/">quick start</a> · <a href="https://herdr.dev/docs/">docs</a>
</p>

<p align="center">
  English · <a href="README.zh-CN.md">简体中文</a>
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-666666?labelColor=333333" alt="Apache 2.0 license" /></a>
  <a href="https://github.com/herdrdev/herdr/releases"><img src="https://img.shields.io/github/downloads/herdrdev/herdr/total?labelColor=333333&color=666666" alt="total GitHub release downloads" /></a>
  <a href="https://github.com/herdrdev/herdr/stargazers"><img src="https://img.shields.io/github/stars/herdrdev/herdr?labelColor=333333&color=666666&logo=github" alt="GitHub stars" /></a>
  <a href="https://github.com/herdrdev/herdr/releases/latest"><img src="https://img.shields.io/github/v/release/herdrdev/herdr?label=release&labelColor=333333&color=666666" alt="latest stable release" /></a>
  <a href="https://formulae.brew.sh/formula/herdr"><img src="https://img.shields.io/homebrew/v/herdr?label=homebrew&labelColor=333333&color=666666" alt="Homebrew version" /></a>
  <a href="https://x.com/herdrdev"><img src="https://img.shields.io/badge/follow-%40herdrdev-000000?logo=x&logoColor=white" alt="follow @herdrdev on X" /></a>
</p>

---

https://github.com/user-attachments/assets/043ec09f-4bdd-41d5-aee0-8fda6b83e267

**the runtime your coding agents live on.**

- **detach without stopping work** — herdr keeps terminals running in a background server when you close the client or lose your SSH connection. after a server or machine restart, herdr restores the saved layout and can resume supported agent sessions; the original processes do not survive. [session state →](https://herdr.dev/docs/session-state/)
- **several machines, one window** — keep local work and saved ssh machines together, with a combined agent list and independent reconnects. [remote machines →](https://herdr.dev/docs/connecting-machines/)
- **never hunt for the stuck one** — every pane is marked working, blocked, or idle. when an agent stops and needs an answer, herdr says so.
- **agent-native** — agents drive herdr through the cli and socket api: they can spawn panes, prompt each other, and wait until another agent is genuinely blocked. [agent skill →](https://herdr.dev/docs/agent-skill/)
- **runs what you already run** — claude code, codex, cursor, opencode, grok and the rest. herdr doesn't wrap or replace them; it owns their terminals. building an agent? [add herdr support →](https://herdr.dev/docs/add-herdr-support/)
- **keyboard and mouse, both first-class** — tmux-style prefix keys *and* click, drag, split. pick per moment, not per tool.
- **plugins** — extend panes and workflows. [browse the marketplace →](https://herdr.dev/plugins/)
- **one rust binary, no electron** — runs in whatever terminal you already use.

---

## このフォークについて (taketnt/herdr)

このリポジトリは [herdrdev/herdr](https://github.com/herdrdev/herdr) を改変した非公式の版です。上流の開発元はこの版を配布、保証、サポートしていません。不具合はこのリポジトリの版かどうかを確かめてから報告してください。版は `<上流の版>-fork.<コミット>` と表示されます (`herdr --version`)。

この節より下は上流の説明です。下の install の手順では上流の版が入ります。

### 上流からの改変 (2026-12-28 以降)

- 認証付きの loopback TCP で、headless の JSON API を公開する (`tcp-server`)。
- TCP からの自動入力と、手元の操作や監視を 1 つのセッションで併用する。
- UNIX ソケットが使えない環境では、ローカルの IPC を loopback TCP で行う (`HERDR_IPC=tcp`)。
- amateras エージェントの状態を検出する。
- 更新元をこのフォークに替え、版にコミットを表示する。
- Windows ARM64 のネイティブ版を追加する。

すべての差分は [上流との比較](https://github.com/herdrdev/herdr/compare/master...taketnt:herdr:master) とコミット履歴で確認できます。

### 著作権とライセンス

- 上流の herdr の著作権は、それぞれの著作権者にあります。
- このフォークで追加、変更した箇所は Copyright (c) 2026-2027 taketnt (https://github.com/taketnt) で、[BSD 3-Clause License](LICENSE-BSD-3-Clause) で提供します。
  - このフォークで新しく作ったファイルは、先頭の `SPDX-License-Identifier: BSD-3-Clause` で示します。手順書と設定ファイルなど、表記のない新規ファイルも同じです。
  - 上流のファイルに加えた変更は、変更した部分が BSD 3-Clause、残りが Apache License 2.0 です。変更箇所はコミット履歴で確認できます。
  - 次は対象外です。amateras の検出定義 (`amateras.toml`) は上流の `hermes.toml` を写したもので Apache License 2.0、`vendor/` への変更は各ソフトウェアのライセンス (MIT) です。
- 上流の部分は [Apache License 2.0](LICENSE) です。配布物全体を使うときは両方の条件に従ってください。いずれも現状のまま提供し、保証はありません。
- Apache License 2.0 は、商標を使う権利を与えません。

同梱している第三者のソフトウェアには、それぞれのライセンスが適用されます。

| ソフトウェア | ライセンス | このリポジトリでの変更 |
|---|---|---|
| [libghostty-vt](vendor/libghostty-vt/LICENSE) | MIT | [上流 herdr のパッチ](vendor/libghostty-vt.patches.md) |
| [portable-pty](vendor/portable-pty/LICENSE.md) | MIT | [上流 herdr のパッチ](vendor/portable-pty.patches.md)。このフォークで ARM64 に対応 |
| [Microsoft ConPTY](packaging/windows/licenses/Microsoft.Windows.Console.ConPTY-LICENSE.txt) (Windows 版のみ) | MIT | なし ([NOTICE](packaging/windows/licenses/Microsoft.Windows.Console.ConPTY-NOTICE.md)) |

### 改変版の配布と導入

| 環境 | 配り方 |
|---|---|
| macOS (Apple Silicon, Intel)、Windows (x86_64, ARM64) | [Releases](https://github.com/taketnt/herdr/releases) のバイナリ |
| Linux (x86_64, arm64) | 利用するマシンでソースからビルド |

macOS (`~/.local/bin/herdr` に入ります):

```sh
curl -fsSL https://raw.githubusercontent.com/taketnt/herdr/master/scripts/fork/install.sh | sh
```

Windows (PowerShell):

```powershell
curl.exe -fsSL -o herdr-fork.ps1 https://raw.githubusercontent.com/taketnt/herdr/master/scripts/fork/install.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File .\herdr-fork.ps1
```

更新は Herdr の外で `herdr update` を実行します。

### Linux のソースビルド

必要なものを用意します (Debian / Ubuntu の例)。

```sh
sudo apt-get install -y build-essential git curl xz-utils
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
. "$HOME/.cargo/env"

mkdir -p "$HOME/.local/share/herdr/zig"
curl -fsSL "https://ziglang.org/download/0.16.0/zig-$(uname -m)-linux-0.16.0.tar.xz" |
  tar -xJ --strip-components=1 -C "$HOME/.local/share/herdr/zig"
```

ビルドして `~/.local/bin/herdr` に入れます。

```sh
curl -fsSL https://raw.githubusercontent.com/taketnt/herdr/master/scripts/fork/install.sh | sh
```

以後は `herdr update` が `master` を取得してビルドします。

公開の手順と設定は [scripts/fork/README.md](scripts/fork/README.md) を参照してください。

## install

```bash
curl -fsSL https://herdr.dev/install.sh | sh
```

or `brew install herdr` · `mise use -g herdr` · windows: `powershell -ExecutionPolicy Bypass -c "irm https://herdr.dev/install.ps1 | iex"` · [endpoint-protected Windows](https://herdr.dev/docs/windows-beta/) · [binaries](https://github.com/herdrdev/herdr/releases)

then start it where the work lives:

```bash
herdr
```

run your agents, split panes, walk away. `ctrl+b q` detaches, `herdr` reattaches. [quick start →](https://herdr.dev/docs/quick-start/)

## docs

everything lives at [herdr.dev/docs](https://herdr.dev/docs/): [quick start](https://herdr.dev/docs/quick-start/) · [concepts](https://herdr.dev/docs/concepts/) · [supported agents](https://herdr.dev/docs/agents/) · [keyboard](https://herdr.dev/docs/keyboard/) · [configuration](https://herdr.dev/docs/configuration/) · [session state](https://herdr.dev/docs/session-state/) · [connecting machines](https://herdr.dev/docs/connecting-machines/) · [remote](https://herdr.dev/docs/persistence-remote/) · [integrations](https://herdr.dev/docs/integrations/) · [add herdr support to your agent](https://herdr.dev/docs/add-herdr-support/) · [plugins](https://herdr.dev/docs/plugins/) · [socket api](https://herdr.dev/docs/socket-api/)

## thanks

every past sponsor and backer is listed in [SPONSORS.md](./SPONSORS.md) — thank you 🐑

enterprise / partnership: hey@herdr.dev

## agent instructions

if you are an ai agent helping with this repository, read [`AGENTS.md`](./AGENTS.md) before making changes and read [`CONTRIBUTING.md`](./CONTRIBUTING.md) before opening issues or PRs.

## development

```bash
git clone https://github.com/herdrdev/herdr
cd herdr
cargo build --release

just test        # unit tests
just check       # formatting, tests, and maintenance checks
```

## license

Herdr is licensed under the [Apache License 2.0](LICENSE).

Parts added or changed by the taketnt fork are licensed under the [BSD 3-Clause License](LICENSE-BSD-3-Clause); see the section about this fork above.
