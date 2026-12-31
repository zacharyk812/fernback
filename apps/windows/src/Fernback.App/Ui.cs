using Fernback.Core.Models;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Fernback.App;

/// <summary>Small conversions for x:Bind.</summary>
public static class Ui
{
    public static bool Not(bool value) => !value;

    public static Visibility HideIf(bool value) => value ? Visibility.Collapsed : Visibility.Visible;

    public static Visibility ShowText(string? value) => string.IsNullOrEmpty(value) ? Visibility.Collapsed : Visibility.Visible;

    public static InfoBarSeverity Severity(NoticeKind kind) => kind switch
    {
        NoticeKind.Success => InfoBarSeverity.Success,
        NoticeKind.Error => InfoBarSeverity.Error,
        _ => InfoBarSeverity.Informational,
    };

    // Segoe Fluent Icons
    public static string TestGlyph(bool hasFailures) => hasFailures ? "\uE7BA" : "\uE9D5";
}
