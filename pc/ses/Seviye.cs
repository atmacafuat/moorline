using System.Runtime.InteropServices;

namespace Ses;

/// <summary>
/// Bluetooth sesinin oturumuna seviye/sessiz/denge. AudioPlaybackConnection'ın sesi Windows ses servisinin (Audiosrv,
/// svchost) oturumunda çalar; varsayılan çıkıştaki oturumlardan yalnız PID'i Audiosrv'ninki (ya da bizimki) olan ve
/// "sistem sesleri" OLMAYANLARA dokunulur. Başka uygulama oturumu ve uç nokta/ana ses seviyesi hiç değişmez.
/// (Yayın yolunda AudioGraph kazancı ve örnek dengesi var.) Dönüş: dokunulan oturum sayısı (0 = BT oturumu bulunamadı).
/// ponytail: yalnız varsayılan çıkış taranır; BT sesi başka çıkışa yönlenirse tüm etkin çıkışları tara.
/// </summary>
static class Seviye
{
    [ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class MMDeviceEnumerator { }

    [ComImport, Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IMMDeviceEnumerator
    {
        int EnumAudioEndpoints(int flow, int mask, out IntPtr devs);
        int GetDefaultAudioEndpoint(int flow, int role, out IMMDevice dev);
    }

    [ComImport, Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IMMDevice
    {
        int Activate(ref Guid iid, int ctx, IntPtr p, [MarshalAs(UnmanagedType.IUnknown)] out object o);
    }

    [ComImport, Guid("77AA99A0-1BD6-484F-8BC7-2C654C9A9B6F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IAudioSessionManager2
    {
        int GetAudioSessionControl(IntPtr g, int f, out IntPtr c);
        int GetSimpleAudioVolume(IntPtr g, int f, out IntPtr v);
        int GetSessionEnumerator(out IAudioSessionEnumerator e);
    }

    [ComImport, Guid("E2F5BB11-0570-40CA-ACDD-3AA01277DEE8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IAudioSessionEnumerator
    {
        int GetCount(out int n);
        int GetSession(int i, out IAudioSessionControl2 c);
    }

    [ComImport, Guid("bfb7ff88-7239-4fc9-8fa2-07c950be9c6d"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IAudioSessionControl2
    {
        int GetState(out int s); int GetDisplayName(out IntPtr s); int SetDisplayName(string s, IntPtr g);
        int GetIconPath(out IntPtr s); int SetIconPath(string s, IntPtr g); int GetGroupingParam(out Guid g);
        int SetGroupingParam(ref Guid g, IntPtr c); int RegisterAudioSessionNotification(IntPtr n);
        int UnregisterAudioSessionNotification(IntPtr n); int GetSessionIdentifier(out IntPtr s);
        int GetSessionInstanceIdentifier(out IntPtr s); int GetProcessId(out uint pid);
        [PreserveSig] int IsSystemSoundsSession();   // S_OK (0) = sistem sesleri
    }

    [DllImport("advapi32", CharSet = CharSet.Unicode)] static extern IntPtr OpenSCManagerW(string m, string d, uint a);
    [DllImport("advapi32", CharSet = CharSet.Unicode)] static extern IntPtr OpenServiceW(IntPtr sc, string ad, uint a);
    [DllImport("advapi32")] static extern bool QueryServiceStatusEx(IntPtr s, int lvl, uint[] buf, int n, out int gerek);
    [DllImport("advapi32")] static extern bool CloseServiceHandle(IntPtr h);

    /// <summary>Audiosrv'nin PID'i (SERVICE_STATUS_PROCESS.dwProcessId, 8. alan); bulunamazsa 0.</summary>
    static uint ServisPid()
    {
        IntPtr sc = OpenSCManagerW(null, null, 1), sv = IntPtr.Zero;   // SC_MANAGER_CONNECT
        try
        {
            if (sc == IntPtr.Zero || (sv = OpenServiceW(sc, "Audiosrv", 4)) == IntPtr.Zero) return 0;   // SERVICE_QUERY_STATUS
            var b = new uint[9];
            return QueryServiceStatusEx(sv, 0, b, 36, out _) ? b[7] : 0;
        }
        finally { if (sv != IntPtr.Zero) CloseServiceHandle(sv); if (sc != IntPtr.Zero) CloseServiceHandle(sc); }
    }

    [ComImport, Guid("87CE5498-68D6-44E5-9215-6DA47EF883D8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface ISimpleAudioVolume
    {
        int SetMasterVolume(float v, IntPtr g);
        int GetMasterVolume(out float v);
        int SetMute(int m, IntPtr g);
    }

    [ComImport, Guid("1C158861-B533-4B30-B1CF-E853E51C59B8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IChannelAudioVolume
    {
        int GetChannelCount(out uint n);
        int SetChannelVolume(uint i, float v, IntPtr g);
    }

    public static int Uygula(float v, bool sessiz, float sol, float sag)
    {
        try
        {
            var en = (IMMDeviceEnumerator)new MMDeviceEnumerator();
            if (en.GetDefaultAudioEndpoint(0, 1, out var dev) != 0) return 0;
            var iid = typeof(IAudioSessionManager2).GUID;
            dev.Activate(ref iid, 23, IntPtr.Zero, out var o);
            ((IAudioSessionManager2)o).GetSessionEnumerator(out var e);
            e.GetCount(out int n);
            uint ben = (uint)Environment.ProcessId, srv = ServisPid(); int say = 0;
            for (int i = 0; i < n; i++)
            {
                e.GetSession(i, out var c);
                if (c.GetProcessId(out uint pid) == 0 && (pid == ben || (srv != 0 && pid == srv)) && c.IsSystemSoundsSession() != 0 && c is ISimpleAudioVolume sv)
                {
                    sv.SetMasterVolume(v, IntPtr.Zero); sv.SetMute(sessiz ? 1 : 0, IntPtr.Zero); say++;
                    if (c is IChannelAudioVolume ch && ch.GetChannelCount(out uint k) == 0 && k == 2)
                    { ch.SetChannelVolume(0, sol, IntPtr.Zero); ch.SetChannelVolume(1, sag, IntPtr.Zero); }
                }
            }
            return say;
        }
        catch { return 0; }
    }
}
