---
title: コマンドライン
description: エージェントをビルドし、ターミナルからバックアップ、検索、復元を行います。
---

エージェントにはコマンドラインツールが付いています。今のところ、MacまたはLinuxで[Rust](https://rustup.rs)を使って自分でビルドする必要があります。

> これは試作版です。唯一のバックアップとしては使わないでください。

## ビルドする

```sh
git clone https://github.com/zacharyk812/fernback
cd fernback
export FERNBACK_RESTIC="$(scripts/fetch-restic.sh)"
cd agent && cargo build --release
alias fernback="$PWD/target/release/fernback"
```

## バックアップする

自分だけが読み取れるファイルにパスワードを保存してから、次を実行します。

```sh
# Linuxでは、ドライブは通常/Volumesではなく/mediaか/run/mediaにあります
fernback init --repo /Volumes/Drive/Fernback --password-file ~/.fernback-password ~/Documents
fernback backup
```

## 探して復元する

```sh
fernback search budget
fernback history ~/Documents/Budget.numbers
fernback restore ~/Documents/Budget.numbers --to ~/Restored
```

## バックグラウンドで動かす

```sh
fernback agent install     # Macのみ：今すぐ開始し、以後ログインのたびに開始
fernback agent run         # すべてのシステム：停止するまで動作
fernback status            # 対応が必要なことがあれば終了コード1を返す
fernback agent uninstall
```

## そのほかのコマンド

| コマンド | 内容 |
|---|---|
| `fernback snapshots` | バックアップを一覧表示します |
| `fernback ls <folder>` | フォルダを当時の状態で表示します |
| `fernback prove` | いくつかのファイルを復元してテストします |
| `fernback cleanup --dry-run` | どの古いバックアップが削除されるかを表示します |
| `fernback rebuild` | バックアップからタイムラインを作り直します |
