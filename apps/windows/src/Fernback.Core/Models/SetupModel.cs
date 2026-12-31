using System.Collections.ObjectModel;
using Fernback.Core.Agent;

namespace Fernback.Core.Models;

public sealed class FolderChoice(string path, bool isIncluded) : Observable
{
    private bool _isIncluded = isIncluded;

    public string Path { get; } = path;
    public string Name => TimelinePath.Name(TimelinePath.FromSystem(Path));
    public bool IsIncluded { get => _isIncluded; set => Set(ref _isIncluded, value); }
    public string Label => $"{Name}, {Path}";
}

public enum SetupResult { Done, NotYet, AlreadyExists }

/// <summary>The password is only ever passed through, never kept in a property.</summary>
public sealed class SetupModel : Observable
{
    public const int ShortestPassword = 8;

    private readonly Session _session;
    private string? _repo;
    private string? _error;
    private bool _isBusy;

    public SetupModel(Session session, IPlaces places)
    {
        _session = session;
        Drives = places.Drives();
        foreach (var folder in places.Folders()) Folders.Add(new(folder, true));
        _repo = Drives.Count > 0 ? Drives[0].Repo : null;
    }

    public IReadOnlyList<DriveChoice> Drives { get; }
    public bool HasDrives => Drives.Count > 0;
    public ObservableCollection<FolderChoice> Folders { get; } = [];
    public bool IsBusy { get => _isBusy; private set { if (Set(ref _isBusy, value)) Raise(nameof(IsReady)); } }
    public bool IsReady => !IsBusy;
    public string? Error { get => _error; private set { if (Set(ref _error, value)) Raise(nameof(HasError)); } }
    public bool HasError => Error is not null;

    public string? Repo
    {
        get => _repo;
        set
        {
            if (Set(ref _repo, value)) Raise(null);
        }
    }

    public string RepoText => Repo is null ? "Choose where to keep your backup" : $"Your backup goes in {Repo}";

    /// <summary>A backup on the same drive is lost along with the files.</summary>
    public bool IsOnSameDrive => Repo is { } repo && Included.Any(folder => DriveOf(folder).Equals(DriveOf(repo), StringComparison.OrdinalIgnoreCase));

    public void AddFolder(string path)
    {
        var known = Folders.FirstOrDefault(folder => folder.Path.Equals(path, StringComparison.OrdinalIgnoreCase));
        if (known is not null) known.IsIncluded = true;
        else Folders.Add(new(path, true));
        Raise(null);
    }

    public void Refresh() => Raise(null);

    /// <summary>The first thing to fix, or null if setup can start.</summary>
    public string? Check(string password, string confirmation, bool understands)
    {
        if (Repo is not { } repo) return "Choose a drive or folder for your backup.";
        if (!Included.Any()) return "Choose at least one folder to back up.";
        if (Included.FirstOrDefault(folder => Overlaps(folder, repo)) is { } clash) return $"Your backup can't be kept inside {clash}, because that folder is being backed up. Choose another place.";
        if (password.Length < ShortestPassword) return $"Use a password with at least {ShortestPassword} characters.";
        if (password != password.Trim() || password.AsSpan().ContainsAny('\r', '\n')) return "The password can't start or end with a space.";
        if (password != confirmation) return "The passwords don't match. Type them again.";
        return understands ? null : "Confirm that you've saved your password.";
    }

    public async Task<SetupResult> StartAsync(string password, string confirmation, bool understands, bool useExisting = false)
    {
        if (IsBusy) return SetupResult.NotYet;
        Error = Check(password, confirmation, understands);
        if (HasError) return SetupResult.NotYet;
        IsBusy = true;
        try
        {
            await _session.Agent.SetUpAsync(Repo!, [.. Included], password, useExisting);
            return SetupResult.Done;
        }
        catch (AgentException error) when (error.Code == AgentException.AlreadyExists)
        {
            return SetupResult.AlreadyExists;
        }
        catch (AgentException error)
        {
            Error = error.Message;
            return SetupResult.NotYet;
        }
        finally
        {
            IsBusy = false;
        }
    }

    private IEnumerable<string> Included => Folders.Where(folder => folder.IsIncluded).Select(folder => folder.Path);

    private static bool Overlaps(string folder, string repo) =>
        TimelinePath.IsInside(TimelinePath.FromSystem(repo), TimelinePath.FromSystem(folder));

    private static string DriveOf(string path) => TimelinePath.FromSystem(path).Split('/')[1];
}
