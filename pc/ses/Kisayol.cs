using System.Runtime.InteropServices;

namespace Ses;

/// <summary>
/// Genel kısayollar (RegisterHotKey, kendi ileti döngüsü iş parçacığında; GetMessage bekler, döngüde bekleme yok):
/// 1 Ctrl+Alt+M sessiz, 2 Ctrl+Alt+Yukarı seviye +, 3 Ctrl+Alt+Aşağı seviye −. Başka uygulama aldıysa Durum'da false.
/// </summary>
static class Kisayol
{
    [DllImport("user32")] static extern bool RegisterHotKey(IntPtr h, int id, uint mod, uint vk);
    [DllImport("user32")] static extern bool UnregisterHotKey(IntPtr h, int id);
    [DllImport("user32")] static extern int GetMessageW(out MSG m, IntPtr h, uint a, uint b);
    [DllImport("user32")] static extern bool PostThreadMessageW(uint t, uint m, IntPtr w, IntPtr l);
    [DllImport("kernel32")] static extern uint GetCurrentThreadId();
    [StructLayout(LayoutKind.Sequential)] struct MSG { public IntPtr h; public uint m; public IntPtr w, l; public uint t; public int x, y; }

    const uint ALT = 1, CTRL = 2, TEKRARSIZ = 0x4000;
    static readonly (int id, uint mod, uint vk)[] TUS = { (1, CTRL | ALT | TEKRARSIZ, 0x4D), (2, CTRL | ALT, 0x26), (3, CTRL | ALT, 0x28) };
    static Thread is_;
    static uint tid;
    public static object Durum = new { acik = false };

    public static void Ayarla(bool acik, Action<int> f)
    {
        if (is_ != null) { PostThreadMessageW(tid, 0x12, 0, 0); is_.Join(1000); is_ = null; }   // WM_QUIT
        Durum = new { acik = false };
        if (!acik) return;
        using var hazir = new ManualResetEventSlim();
        is_ = new Thread(() =>
        {
            tid = GetCurrentThreadId();
            var ok = TUS.Select(t => RegisterHotKey(0, t.id, t.mod, t.vk)).ToArray();
            Durum = new { acik = true, sessiz = ok[0], artir = ok[1], azalt = ok[2] };
            hazir.Set();
            while (GetMessageW(out var m, 0, 0, 0) > 0)
                if (m.m == 0x312) try { f((int)m.w); } catch { }
            foreach (var t in TUS) UnregisterHotKey(0, t.id);
        }) { IsBackground = true, Name = "ses-kisayol" };
        is_.Start();
        hazir.Wait(2000);
    }
}
