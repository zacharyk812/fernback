---
title: How it works
description: What Fernback does every hour and every day, and what is inside a backup.
---

A small program, called the agent, runs in the background. The app only shows you what the agent is doing, so backups carry on when the app is closed.

## Every hour

The agent saves what changed since the last backup. <span class="only-mac">On battery it waits three hours instead, and below 20% it stops until you plug in. </span>If your computer was asleep, it catches up when it wakes.

<div class="only-mac">

Hourly backups rely on macOS to say which files changed. Once a day, the agent scans everything, to catch anything that was missed.

</div>
<div class="only-windows">

On Windows, the agent looks at every file each time to see what changed. Asking Windows what changed, which is quicker, is planned.

</div>
<div class="only-linux">

On Linux, the agent looks at every file each time to see what changed.

</div>

## Every day

The agent restores up to 50 random files and compares them with the originals. This finds a failing drive before you need it.

- If a file fails, the agent tells you, and tests that file again each time until it passes
- Until then, it doesn't delete any old backups

## What's inside a backup

Fernback uses [restic](https://restic.net), a well-known open source backup engine. It encrypts everything, and stores identical data only once, so ten versions of a file don't take ten times the space.

## When something is wrong

You hear about it when:

- there has been no backup for three days
- three backups in a row have failed
- a file has failed its restore test
- some files or folders can't be read
