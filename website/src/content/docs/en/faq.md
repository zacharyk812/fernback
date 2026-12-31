---
title: Questions
description: Accounts, passwords, network drives, Linux, and how Fernback compares with what you have.
---

## Can I use it today?

Not for backups you depend on. The background agent and [command line](/docs/command-line/) work on Mac, and the apps are being built.

## How is it different from what my computer has?

<div class="only-mac">

Fernback runs on Windows too, tests its own backups every day, and uses an open format that other tools can read. Time Machine is built into macOS and has had many years of use. Until Fernback has a stable release, keep Time Machine on.

</div>
<div class="only-windows">

Windows Backup saves your folders and settings to OneDrive. Fernback saves to a drive you own, without an account, and keeps old versions you can browse. It also tests its own backups every day, and uses an open format that other tools can read. Until Fernback has a stable release, keep using what you have now.

</div>
<div class="only-linux">

Many Linux backup tools do one part well. Fernback uses one of them, restic, and adds the schedule, a searchable timeline, and a restore test every day. If you already have restic set up the way you like, you may not need Fernback.

</div>

## Do I need an account?

No. There is no account, no subscription, and no cloud service.

## Can I back up to a network drive or the cloud?

Not yet. The first version is for external drives. Network drives and cloud storage are planned.

## I forgot my password

Then the backup can't be opened by anyone. If the original files are still on your computer, start a new backup with a new password.

## Does it back up apps and the whole system?

It backs up files. It can't restore a whole computer, so you would reinstall your system first and then bring your files back.

## Is there a Linux app?

There's no desktop app yet. It's planned after the Mac and Windows apps. The agent already passes its tests on Linux, and the [command line](/docs/command-line/) works there.
