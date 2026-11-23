using Windows.Devices.Enumeration;
using Windows.Media.Audio;

namespace Ses;

/// <summary>
/// Yol 1: PC Bluetooth A2DP alıcısı (AudioPlaybackConnection, 19041+). DeviceWatcher eşleşmiş kaynakları izler;
/// seçili cihaz kopunca bağlantı kapanır, cihaz yeniden görününce (Added/Updated) ya da 5 sn'de bir yeniden açılır.
/// </summary>
sealed class Bt
{
    public readonly Dictionary<string, string> Cihazlar = new();
    DeviceWatcher izci;
    AudioPlaybackConnection bag;
    System.Threading.Timer yeniden;
    public string Secili = "";
    public bool Oto = true;           // kendiliğinden bağlanma: seçili cihaz görünür olunca / kopunca yeniden aç
    string hatirla = "";              // Oto: kullanıcı kesmediyse beklenen cihaz
    public string Asama = "kapali";   // kapali | bekliyor | bagli | hata
    public string Hata = "";
    public event Action Degisti;
    readonly SemaphoreSlim kilit = new(1, 1);

    public static async Task<List<(string id, string ad)>> Liste()
    {
        var l = await DeviceInformation.FindAllAsync(AudioPlaybackConnection.GetDeviceSelector());
        return l.Select(d => (d.Id, d.Name)).ToList();
    }

    public void Izle()
    {
        if (izci != null) return;
        izci = DeviceInformation.CreateWatcher(AudioPlaybackConnection.GetDeviceSelector());
        izci.Added += (w, d) => { lock (Cihazlar) Cihazlar[d.Id] = d.Name; Degisti?.Invoke(); if (Oto && d.Id == Hedef) _ = Baglan(Hedef); };
        izci.Removed += (_, d) => { lock (Cihazlar) Cihazlar.Remove(d.Id); Degisti?.Invoke(); };
        izci.Updated += (w, d) => { if (Oto && d.Id == Hedef && Asama != "bagli") _ = Baglan(Hedef); };
        izci.Start();
    }

    public void Birak()
    {
        Kes(false);
        if (izci != null && izci.Status is DeviceWatcherStatus.Started or DeviceWatcherStatus.EnumerationCompleted) izci.Stop();
        izci = null;
    }

    string Hedef => Secili != "" ? Secili : hatirla;

    /// <summary>Oto açıkken id hatırlanır: cihaz şimdi görünmüyorsa görününce bağlanır.</summary>
    public Task Baglan(string id) { Secili = hatirla = id ?? ""; return Ac(); }

    public void Kes(bool kullanici = true)
    {
        Secili = "";
        if (kullanici) hatirla = "";
        yeniden?.Dispose(); yeniden = null;
        var b = Interlocked.Exchange(ref bag, null);
        b?.Dispose();
        Asama = "kapali"; Hata = "";
        Degisti?.Invoke();
    }

    async Task Ac()
    {
        if (Secili == "" || !await kilit.WaitAsync(0)) return;
        try
        {
            if (bag != null && Asama == "bagli") return;
            bag?.Dispose(); bag = null;
            Asama = "bekliyor"; Degisti?.Invoke();
            var b = AudioPlaybackConnection.TryCreateFromId(Secili);
            if (b == null) { Asama = "hata"; Hata = "cihaz yok"; Planla(); return; }
            b.StateChanged += (s, _) =>
            {
                if (s.State == AudioPlaybackConnectionState.Closed && s == bag && Secili != "") { Asama = Oto ? "bekliyor" : "kapali"; Degisti?.Invoke(); Planla(); }
            };
            bag = b;
            await b.StartAsync();
            var r = await b.OpenAsync();
            if (b != bag) { b.Dispose(); return; }   // beklerken kesildi (X): açılan bağlantıyı bırak
            if (r.Status == AudioPlaybackConnectionOpenResultStatus.Success) { Asama = "bagli"; Hata = ""; yeniden?.Dispose(); yeniden = null; }
            else { Asama = "bekliyor"; Hata = r.Status.ToString(); Planla(); }
        }
        catch (Exception e) { if (Secili != "") { Asama = "hata"; Hata = e.Message; Planla(); } }
        finally { kilit.Release(); Degisti?.Invoke(); }
    }

    void Planla()   // kendiliğinden yeniden bağlanma: 5 sn'de bir (tek zamanlayıcı)
    {
        if (Secili == "" || !Oto) return;
        yeniden ??= new System.Threading.Timer(_ => _ = Ac(), null, 5000, 5000);
    }
}
