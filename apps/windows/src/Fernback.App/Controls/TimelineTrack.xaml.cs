using Fernback.Core.Agent;
using Fernback.Core.Models;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;

namespace Fernback.App.Controls;

/// <summary>A slider over every backup. It hides while there's only one.</summary>
public sealed partial class TimelineTrack : UserControl
{
    private const double ThumbInset = 10, LabelWidth = 84, ClosestMarks = 3, DotHeight = 43, DotRadius = 2.5;

    private BrowseModel? _model;
    private Func<DateTimeOffset> _now = () => DateTimeOffset.Now;
    private IReadOnlyList<Snapshot>? _drawn;
    private IReadOnlyList<int>? _drawnChanges;
    private bool _isUpdating;

    public TimelineTrack() => InitializeComponent();

    /// <summary>Whether to mark where the selected file changed.</summary>
    public bool ShowsChanges
    {
        get;
        set
        {
            field = value;
            Marked.Height = value ? 46 : 40;
        }
    } = true;

    public void Attach(BrowseModel model, Func<DateTimeOffset> now)
    {
        (_model, _now) = (model, now);
        model.PropertyChanged += (_, _) => Update();
        Update();
    }

    private void Update()
    {
        _isUpdating = true;
        Slider.Maximum = _model!.LastIndex;
        Slider.Value = Math.Max(0, _model.Index);
        _isUpdating = false;
        Visibility = _model.LastIndex > 0 ? Visibility.Visible : Visibility.Collapsed;
        AutomationProperties.SetHelpText(Slider, ShowsChanges && _model.Changes.Count > 0 ? $"{_model.Moment}. {_model.ChangesText} in {Format.Count(_model.Changes.Count, "backup", "backups")}" : _model.Moment);
        if (!ReferenceEquals(_drawn, _model.Snapshots)) Draw();
        else if (!ReferenceEquals(_drawnChanges, _model.Changes)) DrawChanges();
    }

    private void Draw()
    {
        var width = Slider.ActualWidth - 2 * ThumbInset;
        if (_model is null || width <= 0) return;
        var snapshots = _drawn = _model.Snapshots;
        var step = Step(width);
        var labels = TimelineLabels.Pick(snapshots, _now(), width, LabelWidth);
        var named = labels.Select(label => label.Index).ToHashSet();
        var (marks, dayMarks) = (new GeometryGroup(), new GeometryGroup());
        var last = double.NegativeInfinity;
        for (var i = 0; i < snapshots.Count; i++)
        {
            var x = Math.Round(ThumbInset + i * step) + 0.5;
            if (named.Contains(i)) dayMarks.Children.Add(Line(x, 2));
            else if (x - last < ClosestMarks) continue;
            else marks.Children.Add(Line(x, 7));
            last = x;
        }
        (Marks.Data, DayMarks.Data) = (marks, dayMarks);

        Labels.Children.Clear();
        foreach (var label in labels)
        {
            var text = new TextBlock { Text = label.Text, Width = LabelWidth, TextAlignment = TextAlignment.Center, Style = (Style)Application.Current.Resources["SecondaryCaptionStyle"] };
            Canvas.SetLeft(text, ThumbInset + label.Index * step - LabelWidth / 2);
            Labels.Children.Add(text);
        }
        DrawChanges();

        static LineGeometry Line(double x, double top) => new() { StartPoint = new Point(x, top), EndPoint = new Point(x, 14) };
    }

    private void DrawChanges()
    {
        _drawnChanges = _model!.Changes;
        if (!ShowsChanges) return;
        var step = Step(Slider.ActualWidth - 2 * ThumbInset);
        var dots = new GeometryGroup();
        foreach (var i in _drawnChanges)
            dots.Children.Add(new EllipseGeometry { Center = new Point(ThumbInset + i * step, DotHeight), RadiusX = DotRadius, RadiusY = DotRadius });
        ChangeDots.Data = dots;
    }

    private double Step(double width) => _model!.LastIndex > 0 ? width / _model.LastIndex : 0;

    private void OnSizeChanged(object sender, SizeChangedEventArgs args) => Draw();

    private async void OnValueChanged(object sender, RangeBaseValueChangedEventArgs args)
    {
        if (!_isUpdating && _model is not null) await _model.SelectAsync((int)args.NewValue);
    }
}
