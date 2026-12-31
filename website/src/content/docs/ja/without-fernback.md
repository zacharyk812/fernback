---
title: Fernbackなしで復元する
description: どのコンピュータでも、resticを使ってバックアップを開けます。
---

バックアップは、通常の[restic](https://restic.net)リポジトリです。必要なのは、restic、ドライブ、パスワードです。Mac、Windows、Linuxで使えます。

## バックアップを一覧表示する

```sh
restic -r /Volumes/Drive/Fernback snapshots
```

1行が1つのバックアップです。フルバックアップに付いているタグは`fernback`だけです。その間にある小さなバックアップには、`fernback-base`で始まるタグも付いています。

## すべてを取り戻す

まず、最新のフルバックアップを復元します。

```sh
restic -r /Volumes/Drive/Fernback restore <id> --target ~/Restored
```

次に、それより後の小さなバックアップを、古いものから順に、1つずつ同じフォルダに復元します。最後のフルバックアップ以降に削除したファイルも、そこに含まれます。

## ファイルを1つ取り戻す

```sh
restic -r /Volumes/Drive/Fernback find "Budget.numbers"
restic -r /Volumes/Drive/Fernback restore <id> --include "Budget.numbers" --target ~/Restored
```
