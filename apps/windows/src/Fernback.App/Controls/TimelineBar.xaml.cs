using Fernback.Core.Models;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;

namespace Fernback.App.Controls;

/// <summary>Moves through backups with a timeline, step buttons, or a calendar.</summary>
public sealed partial class TimelineBar : UserControl
{
    private BrowseModel? _model;
    private HashSet<DateTime> _days = [];
    private bool _isUpdating;

    public TimelineBar() => InitializeComponent();

    public void Attach(BrowseModel model, Func<DateTimeOffset> now)
    {
        _model = model;
        Track.Attach(model, now);
        model.PropertyChanged += (_, _) => Update();
        Update();
    }

    private void Update()
    {
        var hasChoice = _model!.LastIndex > 0;
        DayButton.IsEnabled = hasChoice;
        LatestButton.Visibility = hasChoice ? Visibility.Visible : Visibility.Collapsed;

        if (Moment.Text != _model.Moment)
        {
            Moment.Text = _model.Moment;
            AutomationProperties.SetName(DayButton, $"{_model.Moment}. Go to a day");
            FrameworkElementAutomationPeer.FromElement(Moment)?.RaiseAutomationEvent(AutomationEvents.LiveRegionChanged);
        }
        Position.Text = _model.Position;
        LegendText.Text = _model.ChangesText;
        Legend.Visibility = hasChoice && _model.Changes.Count > 0 ? Visibility.Visible : Visibility.Collapsed;
        EarlierButton.IsEnabled = _model.CanGoOlder;
        LaterButton.IsEnabled = LatestButton.IsEnabled = _model.CanGoNewer;
    }

    private async void OnEarlier(object sender, RoutedEventArgs args) => await _model!.SelectAsync(_model.Index - 1);

    private async void OnLater(object sender, RoutedEventArgs args) => await _model!.SelectAsync(_model.Index + 1);

    private async void OnLatest(object sender, RoutedEventArgs args) => await _model!.SelectAsync(_model.LastIndex);

    private void OnCalendarOpening(object sender, object args)
    {
        if (_model?.Selected is not { } selected) return;
        _isUpdating = true;
        _days = [.. _model.Snapshots.Select(snapshot => Format.Local(snapshot.Time).Date)];
        Calendar.MinDate = Format.Local(_model.Snapshots[0].Time);
        Calendar.MaxDate = Format.Local(_model.Snapshots[^1].Time);
        Calendar.SelectedDates.Clear();
        Calendar.SelectedDates.Add(Format.Local(selected.Time));
        Calendar.SetDisplayDate(Format.Local(selected.Time));
        _isUpdating = false;
    }

    private void OnDayChanging(CalendarView sender, CalendarViewDayItemChangingEventArgs args) =>
        args.Item.IsBlackout = !_days.Contains(args.Item.Date.Date);

    private async void OnDayPicked(CalendarView sender, CalendarViewSelectedDatesChangedEventArgs args)
    {
        if (_isUpdating || args.AddedDates.Count == 0) return;
        DayButton.Flyout.Hide();
        await _model!.SelectDayAsync(args.AddedDates[0].Date);
    }
}
