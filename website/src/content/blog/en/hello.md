---
title: Why we’re making Fernback
description: Your computer already comes with a backup app. Here’s what we think is missing, and where the project stands.
date: 2026-12-30
---

Mac and Windows both come with a way to back up. So why make another one?

Because a backup has one job, and it’s easy to find out too late that it didn’t do it. We want an app that saves your files often, lets you go back to any version, and proves that they can be restored before you need them.

## What we want it to do

**Save often, without getting in the way.** Fernback backs up every hour to a drive you own. Unplug the drive when you need to, and it catches up when the drive is back.

**Make old versions easy to find.** You move along a timeline and see your folders the way they were. Files you deleted are still there, and search finds them.

**Test itself.** Every day, Fernback restores up to 50 random files and compares them with the originals. If one fails, it tells you, and it stops deleting old backups until the test passes. [How it works](/docs/how-it-works/) explains this in more detail.

**Feel at home.** The Mac app is made for the Mac, and the Windows app is made for Windows. They share the part that makes backups, not their looks.

**Never lock you in.** All of the code is open source. Your backup uses an open format, so you can [read it without Fernback](/docs/without-fernback/).

## Where it stands

There’s no release yet. The agent, which is the part that makes backups, works on Mac and passes its tests on Windows and Linux. The Mac and Windows apps are being built.

It’s a prototype, so please don’t use it as your only backup. We keep a list of [known limits](/docs/known-limits/), and we’d rather you hear about them from us.

## What’s next

The first version is for external drives. Network drives, cloud storage, and a Linux app come later.

You can [follow the project on GitHub](https://github.com/zacharyk812/fernback). If something is missing, or you’ve lost files in a way we should know about, tell us there.
