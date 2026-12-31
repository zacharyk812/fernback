using System.ComponentModel;
using System.Diagnostics;
using System.Runtime.InteropServices;

namespace Fernback.App.Smoke;

/// <summary>Starts an app without administrator rights from a program that has them.</summary>
internal static unsafe partial class StandardUser
{
    private const uint TokenAccess = 0x2 | 0x1 | 0x8 | 0x80 | 0x100; // Duplicate, assign, query, and change defaults and the session.
    private const int TokenIntegrityLevel = 25;
    private const uint IntegrityGroup = 0x20;

    public static Process Start(string exe, string arguments)
    {
        Check(OpenProcessToken(Process.GetCurrentProcess().Handle, TokenAccess, out var mine));
        Check(DuplicateTokenEx(mine, TokenAccess, 0, 2, 1, out var token));
        Check(ConvertStringSidToSid("S-1-16-8192", out var medium));
        var label = new Label { Sid = medium, Attributes = IntegrityGroup };
        Check(SetTokenInformation(token, TokenIntegrityLevel, &label, (uint)sizeof(Label)));

        var startup = new StartupInfo { Size = (uint)sizeof(StartupInfo) };
        ProcessInfo started;
        fixed (char* command = $"\"{exe}\" {arguments}\0")
            Check(CreateProcessWithToken(token, 0, null, command, 0, 0, null, &startup, &started));
        return Process.GetProcessById((int)started.ProcessId);
    }

    private static void Check(bool worked)
    {
        if (!worked) throw new Win32Exception();
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct Label
    {
        public nint Sid;
        public uint Attributes;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct StartupInfo
    {
        public uint Size;
        public nint Reserved, Desktop, Title;
        public uint X, Y, Width, Height, Columns, Rows, Fill, Flags;
        public ushort ShowWindow, ReservedSize;
        public nint ReservedData, Input, Output, Error;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct ProcessInfo
    {
        public nint Process, Thread;
        public uint ProcessId, ThreadId;
    }

    [LibraryImport("advapi32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool OpenProcessToken(nint process, uint access, out nint token);

    [LibraryImport("advapi32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool DuplicateTokenEx(nint token, uint access, nint attributes, int level, int type, out nint copy);

    [LibraryImport("advapi32.dll", EntryPoint = "ConvertStringSidToSidW", SetLastError = true, StringMarshalling = StringMarshalling.Utf16)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool ConvertStringSidToSid(string text, out nint sid);

    [LibraryImport("advapi32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool SetTokenInformation(nint token, int kind, Label* value, uint size);

    [LibraryImport("advapi32.dll", EntryPoint = "CreateProcessWithTokenW", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool CreateProcessWithToken(nint token, uint logon, char* application, char* command, uint flags, nint environment, char* folder, StartupInfo* startup, ProcessInfo* started);
}
