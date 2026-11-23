using System.Text.RegularExpressions;
using Windows.Media.Control;

namespace Ses;

/// <summary>
/// Telefonun "şimdi çalan"ı + oynat/durdur/geç/geri: Windows medya oturumları (GSMTC). Bluetooth'ta Windows telefonun
/// AVRCP'sini bir medya oturumu olarak gösterirse onu bulur; yoksa Destek=false (Windows'ta AVRCP denetleyicisine genel
/// bir API yok, L2CAP kullanıcı kipinde açılamaz: kendimiz süremeyiz). Yalnız BT yolunda açıktır (Ac/Kapat).
/// Telefon oturumu: kimliği bluetooth/avrcp/cihaz adını içeren, ya da BT bağlandıktan SONRA beliren .exe/paket olmayan oturum.
/// ponytail: oturum kimliği cihazla ölçülmedi; Kaynaklar durumda görünür, ölçünce eşleşme tek satırda sıkılaştırılır.
/// </summary>
sealed class Medya
{
    GlobalSystemMediaTransportControlsSessionManager yon;
    GlobalSystemMediaTransportControlsSession ot;
    HashSet<string> once;            // BT bağlanmadan önce var olan oturumlar
    string cihaz = "";
    public string Baslik = "", Sanatci = "", Kaynak = "";
    public bool Caliyor;
    public string[] Kaynaklar = Array.Empty<string>();
    public byte[] Kapak; public string KapakTip = ""; public int KapakNo;
    public bool Destek => ot != null;
    public event Action Degisti;
    readonly object kilit = new();

    static readonly Regex BT = new("bluetooth|bth|avrcp", RegexOptions.IgnoreCase);

    public void Ac()
    {
        if (yon != null) return;
        try
        {
            yon = GlobalSystemMediaTransportControlsSessionManager.RequestAsync().AsTask().GetAwaiter().GetResult();
            yon.SessionsChanged += (_, _) => Sec();
            Sec();
        }
        catch { yon = null; }
    }

    public void Kapat()
    {
        lock (kilit) { yon = null; Birak(); once = null; Kaynaklar = Array.Empty<string>(); }
        Degisti?.Invoke();
    }

    /// <summary>BT bağlandı (ad) / koptu (null). Bağlanma anındaki oturumlar "telefonun değil" sayılır.</summary>
    public void Bt(string ad)
    {
        lock (kilit)
        {
            cihaz = ad ?? "";
            once = ad == null ? null : (yon?.GetSessions().Select(s => s.SourceAppUserModelId).ToHashSet() ?? new());
        }
        Sec();
    }

    void Birak()
    {
        if (ot != null) { ot.MediaPropertiesChanged -= Ozellik; ot.PlaybackInfoChanged -= Calma; }
        ot = null; Baslik = Sanatci = Kaynak = ""; Caliyor = false; Kapak = null;
    }

    bool Telefon(string id) =>
        BT.IsMatch(id) || (cihaz != "" && id.Contains(cihaz, StringComparison.OrdinalIgnoreCase))
        || (once != null && !once.Contains(id) && !id.EndsWith(".exe", StringComparison.OrdinalIgnoreCase) && !id.Contains('!'));

    void Sec()
    {
        lock (kilit)
        {
            var l = yon?.GetSessions().ToList() ?? new();
            Kaynaklar = l.Select(s => s.SourceAppUserModelId).ToArray();
            var yeni = once == null ? null : l.FirstOrDefault(s => Telefon(s.SourceAppUserModelId));
            if (yeni?.SourceAppUserModelId != ot?.SourceAppUserModelId)
            {
                Birak();
                if (yeni != null) { ot = yeni; Kaynak = yeni.SourceAppUserModelId; ot.MediaPropertiesChanged += Ozellik; ot.PlaybackInfoChanged += Calma; }
            }
        }
        if (ot != null) { Calma(ot, null); Ozellik(ot, null); }
        Degisti?.Invoke();
    }

    void Calma(GlobalSystemMediaTransportControlsSession s, object _)
    {
        try { Caliyor = s.GetPlaybackInfo()?.PlaybackStatus == GlobalSystemMediaTransportControlsSessionPlaybackStatus.Playing; } catch { }
        Degisti?.Invoke();
    }

    async void Ozellik(GlobalSystemMediaTransportControlsSession s, object _)
    {
        try
        {
            var p = await s.TryGetMediaPropertiesAsync();
            if (s != ot) return;
            string b = p.Title ?? "", a = p.Artist ?? "";
            if (b == Baslik && a == Sanatci && Kapak != null) return;
            Baslik = b; Sanatci = a; Kapak = null; KapakTip = "";
            if (p.Thumbnail != null)
            {
                using var st = await p.Thumbnail.OpenReadAsync();
                if (st.Size is > 0 and <= 1 << 20)
                {
                    var ms = new MemoryStream();
                    await st.AsStreamForRead().CopyToAsync(ms);
                    Kapak = ms.ToArray(); KapakTip = string.IsNullOrEmpty(st.ContentType) ? "image/png" : st.ContentType;
                }
            }
            KapakNo++;
        }
        catch { }
        Degisti?.Invoke();
    }

    /// <summary>oynat (aç/kapa) | gec | geri. Oturum yoksa false.</summary>
    public bool Eylem(string e)
    {
        var s = ot;
        if (s == null) return false;
        try
        {
            var t = e switch { "gec" => s.TrySkipNextAsync(), "geri" => s.TrySkipPreviousAsync(), _ => s.TryTogglePlayPauseAsync() };
            return t.AsTask().Wait(1500) && t.GetResults();
        }
        catch { return false; }
    }
}
