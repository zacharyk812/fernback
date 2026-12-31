---
title: Why Fernback doesn’t have its own backup engine
description: We compared writing our own engine with restic and rustic. One small test settled it.
date: 2026-12-30
---

The part of a backup app that writes to your drive is called the engine. It splits files into pieces, encrypts them, and puts them back together years later. We had three choices: write our own, or use [restic](https://restic.net) or [rustic](https://rustic.cli.rs).

## Why not write our own?

It would be fun, and it would be a mistake. An engine has to be right about encryption, damaged drives, and power cuts, and its bugs may only show up when somebody needs a file back. Restic has had years of people relying on it. A new engine has none.

There’s a second reason. Restic’s format is documented and other tools can read it. If Fernback disappears one day, [your backup still opens](/docs/without-fernback/).

## restic or rustic?

Rustic is a newer tool that uses the same format. It’s written in Rust, like our agent, and it was faster when we tried it. We were ready to pick the younger project if it did better.

Then we backed up a file with a resource fork, which is extra data that some Mac files carry. With rustic 0.12.1 on macOS, a fork bigger than 4 KB came back cut down to 4 KB. Restic kept it whole.

Speed is nice, but a backup that changes your files isn’t one. We chose restic.

## What we add

Restic is a command line tool, and a good one. Fernback adds the parts around it:

- a schedule that copes with sleep and unplugged drives
- a timeline you can browse and search quickly, even with 500,000 files
- a restore test every day
- careful cleanup, which deletes nothing unless a recent test has passed
- apps for people who don’t use a terminal

## This isn’t final

The agent talks to its engine through a small interface, so it can be replaced. Rustic is improving, and we’ll test it again. The question will be the same as last time: do the files come back exactly as they were?
