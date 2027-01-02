using Fernback.Core.Agent;

namespace Fernback.Core.Models;

/// <summary>Every change is saved at once, like Windows Settings.</summary>
public sealed class SettingsModel : Observable, IDisposable
{
    private readonly Session _session;
    private string? _error;
    private bool _isSaving;

    public SettingsModel(Session session)
    {
        _session = session;
        _session.Changed += OnSessionChanged;
        OnSessionChanged();
    }

    public IReadOnlyList<string> Sources { get; private set; } = [];
    public IReadOnlyList<string> Excludes { get; private set; } = [];
    public string Repo => _session.Status?.Repo ?? "";
    public bool CanEdit => !_isSaving && _session.Status is { IsSetUp: true };
    public bool CanRemoveSource => CanEdit && Sources.Count > 1;
    public bool HasExcludes => Excludes.Count > 0;
    public string SourcesText => Format.Count(Sources.Count, "folder", "folders");
    public string ExcludesText => Excludes.Count == 0 ? "Nothing is skipped" : Format.Count(Excludes.Count, "item", "items");
    public string? Error { get => _error; private set { if (Set(ref _error, value)) Raise(nameof(HasError)); } }
    public bool HasError => Error is not null;

    public Task AddSourceAsync(string path)
    {
        var added = TimelinePath.FromSystem(path);
        if (Sources.FirstOrDefault(source => TimelinePath.IsInside(added, TimelinePath.FromSystem(source))) is { } parent)
            return Fail($"{path} is already backed up as part of {parent}.");
        if (Repo.Length > 0 && TimelinePath.IsInside(TimelinePath.FromSystem(Repo), added))
            return Fail("Your backup is kept in that folder, so it can't back itself up.");
        return SaveAsync([.. Sources, path], Excludes);
    }

    public Task RemoveSourceAsync(string path) =>
        Sources.Count > 1 ? SaveAsync([.. Sources.Where(source => source != path)], Excludes) : Fail("Keep at least one folder in your backup.");

    public Task AddExcludeAsync(string text)
    {
        text = text.Trim();
        return text.Length == 0 || Excludes.Contains(text) ? Task.CompletedTask : SaveAsync(Sources, [.. Excludes, text]);
    }

    public Task RemoveExcludeAsync(string text) => SaveAsync(Sources, [.. Excludes.Where(exclude => exclude != text)]);

    public void Dispose() => _session.Changed -= OnSessionChanged;

    private async Task SaveAsync(IReadOnlyList<string> sources, IReadOnlyList<string> excludes)
    {
        if (!CanEdit) return;
        _isSaving = true;
        Error = null;
        Raise(null);
        try
        {
            await _session.Agent.SaveSettingsAsync(sources, excludes);
            (Sources, Excludes) = (sources, excludes);
        }
        catch (AgentException error)
        {
            Error = error.Message;
        }
        _isSaving = false;
        Raise(null);
    }

    private Task Fail(string error)
    {
        Error = error;
        return Task.CompletedTask;
    }

    private void OnSessionChanged()
    {
        if (_isSaving || _session.Status is not { IsSetUp: true } status) return;
        if (!Sources.SequenceEqual(status.Sources)) Sources = status.Sources;
        if (!Excludes.SequenceEqual(status.Excludes)) Excludes = status.Excludes;
        Raise(null);
    }
}
