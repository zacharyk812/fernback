using Fernback.Core.Models;
using Microsoft.UI.Xaml.Controls;
using Windows.Foundation;

namespace Fernback.App.Controls;

/// <summary>Equal cards that fill each row. UniformGridLayout can lose a column to rounding at some display scales.</summary>
public sealed partial class CardLayout : NonVirtualizingLayout
{
    private const double SmallestWidth = 170, Spacing = 12;

    protected override Size MeasureOverride(NonVirtualizingLayoutContext context, Size availableSize)
    {
        var cards = context.Children;
        if (cards.Count == 0) return new Size(0, 0);
        var (columns, width) = Divide(cards.Count, availableSize.Width);
        foreach (var card in cards) card.Measure(new Size(width, double.PositiveInfinity));
        var rows = (cards.Count + columns - 1) / columns;
        return new Size(availableSize.Width, rows * (HeightOf(context) + Spacing) - Spacing);
    }

    protected override Size ArrangeOverride(NonVirtualizingLayoutContext context, Size finalSize)
    {
        var cards = context.Children;
        if (cards.Count == 0) return finalSize;
        var (columns, width) = Divide(cards.Count, finalSize.Width);
        var height = HeightOf(context);
        for (var i = 0; i < cards.Count; i++)
            cards[i].Arrange(new Rect(i % columns * (width + Spacing), i / columns * (height + Spacing), width, height));
        return finalSize;
    }

    private static (int Columns, double Width) Divide(int cards, double width)
    {
        var columns = Format.Columns(cards, (int)((width + Spacing) / (SmallestWidth + Spacing)));
        return (columns, Math.Max(0, (width + Spacing) / columns - Spacing));
    }

    private static double HeightOf(NonVirtualizingLayoutContext context) => context.Children.Max(card => card.DesiredSize.Height);
}
