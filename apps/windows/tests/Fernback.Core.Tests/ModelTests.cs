using System.Runtime.CompilerServices;
using Fernback.Core.Agent;
using Fernback.Core.Demo;
using Fernback.Core.Models;
using static Fernback.Core.Tests.Setup;

namespace Fernback.Core.Tests;

[TestClass]
public class ModelTests
{
    private const string Documents = "/C/Users/Ana/Documents";

    public TestContext TestContext { get; set; } = null!;

    private Task<Session> Connected(DemoScene scene = DemoScene.Healthy) => ConnectedAsync(scene, TestContext.CancellationToken);

    [TestMethod]
    public async Task Browsing_starts_at_the_latest_backup_and_goes_back_in_time()
    {
        using var browse = new BrowseModel(await Connected());
        await browse.LoadAsync();
        Assert.AreEqual("Backup 90 of 90", browse.Position);
        Assert.AreEqual("/C/Users/Ana/Desktop", browse.Path); // The first folder being backed up.
        Assert.IsNotEmpty(browse.Entries);

        await browse.OpenAsync(Documents);
        Assert.IsTrue(browse.Entries[0].IsFolder);
        Assert.DoesNotContain("Old address list.csv", browse.Entries.Select(entry => entry.Name));

        await browse.SelectAsync(1);
        Assert.Contains("Old address list.csv", browse.Entries.Select(entry => entry.Name));
        Assert.IsTrue(browse.Entries.Single(entry => entry.Name == "Old address list.csv").IsDeleted);
        Assert.IsFalse(browse.Entries.Single(entry => entry.Name == "Lease agreement.pdf").IsDeleted);
        await browse.SelectAsync(0);
        Assert.IsFalse(browse.CanGoOlder);
        await browse.OpenAsync($"{Documents}/Thesis");
        string[] crumbs = ["Documents", "Thesis"];
        CollectionAssert.AreEqual(crumbs, browse.Crumbs.Select(crumb => crumb.Name).ToArray());

        Assert.AreEqual(Documents, browse.Above);
        await browse.OpenAsync(browse.Above!);
        Assert.IsNull(browse.Above);
    }

    [TestMethod]
    public async Task Folders_restore_from_the_moment_being_viewed()
    {
        using var browse = new BrowseModel(await Connected());
        await browse.LoadAsync();
        await browse.OpenAsync(Documents);
        await browse.SelectAsync(10);
        Assert.AreEqual(browse.Snapshots[10].Id, browse.Entries.First(entry => entry.IsFolder).Snapshot);
    }

    [TestMethod]
    public async Task A_new_backup_moves_the_latest_view_but_not_an_older_one()
    {
        var session = await Connected();
        using var latest = new BrowseModel(session);
        using var older = new BrowseModel(session);
        await latest.LoadAsync();
        await older.LoadAsync();
        await older.SelectAsync(5);
        await session.BackUpAsync();
        await UntilAsync(() => latest.Snapshots.Count == 91 && older.Snapshots.Count == 91);
        Assert.AreEqual(90, latest.Index);
        Assert.AreEqual(5, older.Index);
    }

    [TestMethod]
    public async Task Picking_a_day_finds_its_last_backup()
    {
        using var browse = new BrowseModel(await Connected());
        await browse.LoadAsync();
        var day = Format.Local(browse.Snapshots[20].Time).Date;
        await browse.SelectDayAsync(day);
        Assert.AreEqual(day, Format.Local(browse.Selected!.Time).Date);
        await browse.SelectDayAsync(day.AddYears(-5));
        Assert.AreEqual(0, browse.Index);
    }

    [TestMethod]
    public async Task Selecting_a_file_marks_where_it_changed()
    {
        var session = await Connected();
        using var browse = new BrowseModel(session);
        await browse.LoadAsync();
        await browse.OpenAsync(Documents);
        var budget = browse.Entries.Single(entry => entry.Name == "Budget.xlsx");
        await browse.FollowAsync(budget);
        var versions = await session.Agent.HistoryAsync(budget.Entry.Path, TestContext.CancellationToken);
        CollectionAssert.AreEquivalent(versions.Select(version => version.First!.Id).ToArray(), browse.Changes.Select(i => browse.Snapshots[i].Id).ToArray());
        Assert.AreEqual("Budget.xlsx changed", browse.ChangesText);
        await browse.FollowAsync(browse.Entries.First(entry => entry.IsFolder));
        Assert.IsEmpty(browse.Changes);
    }

    [TestMethod]
    public async Task There_is_nothing_to_browse_before_the_first_backup()
    {
        using var browse = new BrowseModel(await Connected(DemoScene.Setup));
        await browse.LoadAsync();
        Assert.IsFalse(browse.HasSnapshots);
        Assert.IsTrue(browse.IsEmpty);
        Assert.Contains("first backup", browse.EmptyText);
        await browse.OpenAsync(Documents);
        Assert.IsFalse(browse.Loader.HasError);
        using var search = new SearchModel(await Connected(DemoScene.Setup));
        await search.SearchAsync("budget");
        Assert.IsTrue(search.IsEmpty);
    }

    [TestMethod]
    public async Task Search_finds_deleted_files()
    {
        using var search = new SearchModel(await Connected());
        await Task.WhenAll(search.SearchAsync("bud"), search.SearchAsync("old address"));
        var found = search.Results.Single();
        Assert.IsTrue(found.IsDeleted);
        Assert.StartsWith("Deleted. Last seen", found.Note);
        await search.SearchAsync("no such file");
        Assert.IsTrue(search.IsEmpty);
    }

    [TestMethod]
    public async Task History_shows_every_version_newest_first()
    {
        var session = await Connected();
        var entry = (await session.Agent.SearchAsync("budget", 1, TestContext.CancellationToken))[0];
        using var history = new HistoryModel(session, new(entry, entry.Snapshot, session.Now));
        await history.LoadAsync();
        Assert.AreEqual("6 versions", history.Count);
        Assert.AreEqual("Latest", history.Versions[0].Badge);
        Assert.IsFalse(history.Versions[1].HasBadge);
    }

    [TestMethod]
    public async Task Restoring_reports_how_it_went()
    {
        var session = await Connected();
        var entry = (await session.Agent.SearchAsync("budget", 1, TestContext.CancellationToken))[0];
        await session.RestoreAsync([new(entry, entry.Snapshot, session.Now)], @"D:\Out");
        Assert.AreEqual(NoticeKind.Success, session.Notices[0].Kind);
        Assert.IsFalse(session.Notices[0].HasPaths); // The demo writes nothing, so there is nothing to open.
        await session.RestoreAsync([new(entry with { Path = "/C/gone" }, entry.Snapshot, session.Now)], @"D:\Out");
        Assert.AreEqual(NoticeKind.Error, session.Notices[1].Kind);
        Assert.IsFalse(session.Notices[1].IsRunning);
    }

    [TestMethod]
    public async Task Setup_checks_everything_first()
    {
        var session = await Connected(DemoScene.Setup);
        var setup = new SetupModel(session, new DemoPlaces());
        const string password = "correct horse";
        Assert.Contains("at least", setup.Check("short", "short", true)!);
        Assert.Contains("space", setup.Check(password + " ", password + " ", true)!);
        Assert.Contains("match", setup.Check(password, "correct house", true)!);
        Assert.Contains("saved", setup.Check(password, password, false)!);
        setup.Repo = @"C:\Users\Ana\Documents\Backup";
        Assert.IsTrue(setup.IsOnSameDrive);
        Assert.Contains("can't be kept inside", setup.Check(password, password, true)!);
        setup.Repo = @"E:\Fernback";
        Assert.IsFalse(setup.IsOnSameDrive);
        Assert.AreEqual(SetupResult.NotYet, await setup.StartAsync(password, "", true));
        Assert.AreEqual(SetupResult.Done, await setup.StartAsync(password, password, true));
        await UntilAsync(() => session.Status is { IsSetUp: true, LastBackup: not null });
    }

    [TestMethod]
    public async Task Setup_asks_before_using_an_existing_backup()
    {
        var session = await Connected(DemoScene.Setup);
        var setup = new SetupModel(session, new DemoPlaces()) { Repo = DemoPlaces.UsedRepo };
        Assert.AreEqual(SetupResult.AlreadyExists, await setup.StartAsync("correct horse", "correct horse", true));
        Assert.IsFalse(setup.HasError);
        Assert.IsFalse(session.Status!.IsSetUp);
        Assert.AreEqual(SetupResult.Done, await setup.StartAsync("correct horse", "correct horse", true, useExisting: true));
        await UntilAsync(() => session.Status!.IsSetUp);
    }

    [TestMethod]
    public void No_model_can_hold_the_password()
    {
        var names = typeof(Session).Assembly.GetTypes()
            .Where(type => !type.IsDefined(typeof(CompilerGeneratedAttribute), inherit: false))
            .SelectMany(type => type.GetProperties().Select(property => property.Name).Concat(type.GetFields().Where(field => !field.IsLiteral).Select(field => field.Name)));
        Assert.IsFalse(names.Any(name => name.Contains("password", StringComparison.OrdinalIgnoreCase)));
    }

    [TestMethod]
    public async Task Settings_save_both_lists_and_refuse_bad_ones()
    {
        var session = await Connected();
        using var settings = new SettingsModel(session);
        await settings.AddExcludeAsync(" *.iso ");
        await UntilAsync(() => session.Status!.Excludes.Contains("*.iso"));
        Assert.HasCount(4, session.Status!.Sources);
        await settings.AddSourceAsync(@"C:\Users\Ana\Documents\Taxes");
        Assert.Contains("already backed up", settings.Error!);
        await settings.AddSourceAsync(@"E:\");
        Assert.Contains("kept in that folder", settings.Error!);
        foreach (var source in settings.Sources.Skip(1).ToList())
        {
            await settings.RemoveSourceAsync(source);
            await UntilAsync(() => !session.Status!.Sources.Contains(source) && !settings.Sources.Contains(source));
        }
        Assert.IsFalse(settings.CanRemoveSource);
        await settings.RemoveSourceAsync(settings.Sources[0]);
        Assert.HasCount(1, settings.Sources);
    }

    [TestMethod]
    public async Task Overview_tells_what_to_do()
    {
        var session = await Connected(DemoScene.Problem);
        using var browse = new BrowseModel(session);
        using var digest = new Digest(session);
        using var overview = new OverviewModel(session, browse, digest);
        Assert.AreEqual(Level.Attention, overview.Summary.Level);
        Assert.HasCount(2, overview.Advice);
        Assert.IsFalse(overview.CanBackUp); // It already waits for the drive.
        Assert.IsFalse(overview.CanTest);
        Assert.AreEqual("Backup drive (E:)", overview.Drive.Name);
        Assert.AreEqual("Not connected", overview.Drive.ShortSpace);
        Assert.AreEqual("Waiting for the backup drive", overview.Drive.Activity);
        Assert.StartsWith(@"C:\Users\Ana\Documents\Mail archive.pst: ", overview.Details[0]);
    }

    [TestMethod]
    [DataRow(Phase.BackingUp, "Backing up…")]
    [DataRow(Phase.CleaningUp, "Removing old backups…")]
    [DataRow(Phase.WaitingToRetry, "Trying again soon")]
    [DataRow(Phase.Idle, "Next backup soon")]
    public void The_drive_says_what_is_happening(Phase phase, string expected)
    {
        Assert.AreEqual(expected, DriveSummary.Create(Healthy with { Phase = phase, NextBackup = null }, Now).Activity);
        Assert.AreEqual("Next backup in 30 minutes", DriveSummary.Create(Healthy, Now).Activity);
    }

    [TestMethod]
    public async Task Overview_shows_folders_recent_files_and_the_timeline()
    {
        var session = await Connected();
        using var browse = new BrowseModel(session);
        using var digest = new Digest(session);
        using var overview = new OverviewModel(session, browse, digest);
        Assert.IsFalse(overview.HasTimeline);
        await browse.LoadAsync();
        await UntilAsync(() => overview.HasRecent);
        Assert.StartsWith("90 backups since ", overview.TimelineNote);
        Assert.IsTrue(overview.IsLatest);
        string[] folders = ["Desktop", "Documents", "Pictures", "Projects"];
        CollectionAssert.AreEqual(folders, overview.Folders.Select(folder => folder.Name).ToArray());
        Assert.AreEqual("2 files, 41.8 KB", overview.Folders[0].Detail);
        Assert.HasCount(7, overview.Recent);
        Assert.AreEqual("index.html", overview.Recent[0].Name);
        CollectionAssert.AreEqual(overview.Recent.OrderByDescending(item => item.Entry.Modified).ToArray(), overview.Recent.ToArray());

        var recent = overview.Recent;
        session.Refresh();
        Assert.AreSame(recent, overview.Recent);
        await session.BackUpAsync();
        await UntilAsync(() => overview.TimelineNote.StartsWith("91", StringComparison.Ordinal));
    }

    [TestMethod]
    public async Task A_recent_file_opens_in_the_latest_backup()
    {
        var session = await Connected();
        using var browse = new BrowseModel(session);
        await browse.LoadAsync();
        await browse.SelectAsync(3);
        var entry = (await session.Agent.RecentAsync(Documents, 1, TestContext.CancellationToken))[0];
        string? highlight = null;
        browse.PropertyChanged += (_, _) => highlight = browse.Entries.Count > 0 ? browse.Highlight : highlight;
        await browse.ShowAsync(entry);
        Assert.AreEqual(entry.Path, highlight); // Known by the time the files show.
        Assert.IsFalse(browse.CanGoNewer);
        Assert.AreEqual(TimelinePath.Parent(entry.Path), browse.Path);
        Assert.AreEqual(entry.Path, browse.Highlight);
        await browse.FollowAsync(browse.Entries.Single(item => item.Entry.Path == entry.Path));
        Assert.IsNull(browse.Highlight);
    }

    [TestMethod]
    public async Task Going_back_stays_in_the_same_folder()
    {
        var session = await Connected();
        using var browse = new BrowseModel(session);
        await browse.LoadAsync();
        await browse.OpenAsync(Documents);
        var week = BackupMoment.Pick(browse.Snapshots, session.Now).Single(moment => moment.Name == "A week ago");
        await browse.SelectAsync(week.Snapshot);
        Assert.AreEqual(week.Snapshot, browse.Selected);
        Assert.AreEqual(Documents, browse.Path);
    }

    [TestMethod]
    public async Task Opening_a_folder_does_not_stop_the_backups_from_loading()
    {
        using var browse = new BrowseModel(await Connected());
        await Task.WhenAll(browse.LoadAsync(), browse.OpenAsync(Documents));
        Assert.HasCount(90, browse.Snapshots);
        Assert.IsNotEmpty(browse.Entries);
    }

    [TestMethod]
    public void Moments_to_go_back_to_have_no_duplicates()
    {
        Snapshot[] Backups(params double[] hoursAgo) => [.. hoursAgo.Select(hours => new Snapshot($"{hours}", At(hours), true))];
        string[] Names(params double[] hoursAgo) => [.. BackupMoment.Pick(Backups(hoursAgo), Now).Select(moment => $"{moment.Name} {moment.Snapshot.Id}")];

        Assert.IsEmpty(Names());
        CollectionAssert.AreEqual((string[])["Latest backup 1"], Names(1));
        CollectionAssert.AreEqual((string[])["Latest backup 1", "Oldest backup 30"], Names(30, 1));
        CollectionAssert.AreEqual((string[])["Latest backup 1", "A day ago 25", "A week ago 200", "A month ago 900", "Oldest backup 2000"], Names(2000, 900, 200, 25, 2, 1));
        CollectionAssert.AreEqual((string[])["Latest backup 80", "A week ago 200", "Oldest backup 300"], Names(300, 200, 80));
        Assert.AreEqual("Dec 29", BackupMoment.Pick(Backups(25), Now)[0].When);
        Assert.AreEqual("2:30 PM", BackupMoment.Pick(Backups(1), Now)[0].When.Replace('\u202f', ' '));
    }

    [TestMethod]
    public void Links_have_no_size()
    {
        var link = new EntryItem(new Entry { Path = "/C/Users/Ana/My Music", Name = "My Music", Kind = EntryKind.Link, Size = 0 }, null, Now);
        Assert.AreEqual("", link.Size);
        Assert.AreEqual("My Music, link", link.Description);
    }

    [TestMethod]
    public async Task Problems_seen_before_a_restart_are_not_repeated()
    {
        var file = Path.Combine(Path.GetTempPath(), $"fernback-{Guid.NewGuid():N}", "app.json");
        var reported = 0;
        for (var run = 0; run < 2; run++)
        {
            using var stop = new CancellationTokenSource();
            var session = NewSession(new DemoAgent(DemoScene.Problem, TimeProvider.System), new Preferences(file));
            session.NewProblems += problems => reported += problems.Count;
            _ = session.RunAsync(stop.Token);
            await UntilAsync(() => session.State == AgentState.Running);
            await stop.CancelAsync();
        }
        Assert.AreEqual(2, reported);
        await File.WriteAllTextAsync(file, "damaged", TestContext.CancellationToken);
        Assert.IsTrue(new Preferences(file).KeepInNotificationArea);
        Directory.Delete(Path.GetDirectoryName(file)!, recursive: true);
    }

    [TestMethod]
    public void Drives_name_themselves()
    {
        Assert.AreEqual("Backup Plus (E:)", new DemoPlaces().Drives()[0].Name);
        Assert.AreEqual(@"E:\Fernback", new DemoPlaces().Drives()[0].Repo);
        Assert.IsNotNull(new RealPlaces().Drives());
    }
}
