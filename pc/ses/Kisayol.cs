using System.Runtime.InteropServices;
using System.Windows.Forms;

namespace Ses;

/// <summary>
/// Genel kısayollar + mini oynatıcı, tek STA arayüz iş parçacığında (ilk gerekince açılır, boşta GetMessage bekler).
/// Conch: 1 {mod}+M sessiz, 2 {mod}+Yukarı seviye +, 3 {mod}+Aşağı seviye −; mod varsayılan Ctrl+Alt.
/// Medya tuşları (11 oynat/durdur, 12 sonraki, 13 önceki) yalnız Medya(true) iken alınır (ayar açık + telefon oturumu var):
/// alınınca başka uygulamaya gitmez. Bir Conch tuşu başka uygulamadaysa Durum'da false ve "oneri": üçü de boş olan ilk mod.
/// </summary>
static class Kisayol
{
    [DllImport("user32")] static extern bool RegisterHotKey(IntPtr h, int id, uint mod, uint vk);
    [DllImport("user32")] static extern bool UnregisterHotKey(IntPtr h, int id);

    const uint ALT = 1, CTRL = 2, SHIFT = 4, WIN = 8, TEKRARSIZ = 0x4000;
    public static readonly string[] MODLAR = { "ctrl+alt", "ctrl+alt+shift", "ctrl+shift", "alt+shift", "win+alt" };
    static readonly (int id, uint vk, uint ek)[] CONCH = { (1, 0x4D, TEKRARSIZ), (2, 0x26, 0), (3, 0x28, 0) };
    static readonly (int id, uint vk)[] MEDYA = { (11, 0xB3), (12, 0xB0), (13, 0xB1) };
    static Thread is_;
    static Mini mini;
    static Action<int> f;
    static bool medyaAcik;
    static bool acik_;
    static string mod_ = MODLAR[0], oneri_ = "";
    static bool[] ok_ = { false, false, false };
    public static object Durum => acik_
        ? new { acik = true, mod = mod_, sessiz = ok_[0], artir = ok_[1], azalt = ok_[2], oneri = oneri_, medya = medyaAcik }
        : new { acik = false, mod = mod_, sessiz = false, artir = false, azalt = false, oneri = "", medya = medyaAcik };

    static uint Mod(string m) => (m ?? "").Split('+').Aggregate(0u, (a, k) => a | k switch { "ctrl" => CTRL, "alt" => ALT, "shift" => SHIFT, "win" => WIN, _ => 0u });

    static void Calistir(Action a)
    {
        if (is_ == null)
        {
            using var hazir = new ManualResetEventSlim();
            is_ = new Thread(() =>
            {
                Application.SetHighDpiMode(HighDpiMode.PerMonitorV2);
                mini = new Mini(); _ = mini.Handle;   // tutamaç: gizli kalır, WM_HOTKEY buraya gelir
                hazir.Set();
                Application.Run();
            }) { IsBackground = true, Name = "ses-ui" };
            is_.SetApartmentState(ApartmentState.STA);
            is_.Start();
            hazir.Wait(3000);
        }
        mini.Invoke(a);
    }

    public static void Ayarla(bool acik, string mod, Action<int> geri)
    {
        f = geri;
        if (!MODLAR.Contains(mod)) mod = MODLAR[0];
        mod_ = mod;
        if (!acik && is_ == null) { acik_ = false; return; }
        Calistir(() =>
        {
            var h = mini.Handle;
            foreach (var t in CONCH) UnregisterHotKey(h, t.id);
            acik_ = acik;
            if (!acik) return;
            uint m = Mod(mod);
            var ok = CONCH.Select(t => RegisterHotKey(h, t.id, m | t.ek, t.vk)).ToArray();
            string oneri = "";
            if (ok.Contains(false))
                foreach (var a in MODLAR.Where(x => x != mod))
                {
                    var dene = CONCH.Select(t => RegisterHotKey(h, 20 + t.id, Mod(a), t.vk)).ToArray();
                    foreach (var t in CONCH) UnregisterHotKey(h, 20 + t.id);
                    if (!dene.Contains(false)) { oneri = a; break; }
                }
            ok_ = ok; oneri_ = oneri;
        });
    }

    /// <summary>Medya tuşlarını al (true) ya da Windows'a geri bırak (false).</summary>
    public static void Medya(bool v)
    {
        if (v == medyaAcik) return;
        if (!v && is_ == null) { medyaAcik = false; return; }
        Calistir(() =>
        {
            var h = mini.Handle;
            foreach (var t in MEDYA) UnregisterHotKey(h, t.id);
            medyaAcik = v && MEDYA.Select(t => RegisterHotKey(h, t.id, TEKRARSIZ, t.vk)).ToArray().Any(x => x);
        });
    }

    public static void Goster(Mini.Icerik ic) { if (is_ != null) mini.BeginInvoke(() => mini.Goster(ic)); }

    internal static void Bas(int id) => ThreadPool.QueueUserWorkItem(_ => { try { f?.Invoke(id); } catch { } });

    public static void Bitir()
    {
        if (is_ == null) return;
        try
        {
            Calistir(() =>
            {
                foreach (var t in CONCH) UnregisterHotKey(mini.Handle, t.id);
                foreach (var t in MEDYA) UnregisterHotKey(mini.Handle, t.id);
                Application.ExitThread();
            });
            is_.Join(1000);
        }
        catch { }
    }
}
