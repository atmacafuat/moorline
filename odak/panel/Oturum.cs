using System.IO;
using System.Text.Json;

namespace Odak;

/// <summary>Arayuzsuz Odak mantigi: motor, telefon ayarlarini saklama/geri yukleme, ayar setleri, baglanti kaydi.
/// Pencere kipi ve basliksiz kip ayni sinifi kullanir.</summary>
public sealed class Oturum
{
    public Engine E { get; private set; }
    public bool Started { get; private set; }
    public event Action CapsChanged, StateChanged;
    public event Action<string> Touch;   // geri yukleme/set bu anahtari telefona gonderiyor (arayuz titremesin)
    public event Action Changed;         // set yuklemesi Cfg'deki goruntu/ayna ayarlarini degistirdi

    static readonly string PreFile = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "Odak", "presets.json");
    static readonly string[] PresetKeys = { "codec", "bitrate", "ae", "iso", "exposure_ns", "ev", "af", "lens_position", "awb", "kelvin", "tint", "zoom", "torch" };
    static readonly string[] PhoneKeys = { "codec", "bitrate", "ae", "iso", "exposure_ns", "ev", "af", "lens_position", "awb", "kelvin", "tint", "zoom", "torch", "portrait_blur", "blur_strength", "auto_frame" };

    int restoredSession = -1;
    volatile bool restoring;
    DateTime settleUntil;
    int saving;

    public Oturum() => New(true);

    void New(bool preview)
    {
        var e = new Engine { Mirror = Cfg.I.Mirror, NoWifiDefaults = Cfg.I.Phone.ContainsKey("codec"), PreviewOn = preview };
        e.CapsChanged += () => { if (e == E) CapsChanged?.Invoke(); };
        e.StateChanged += () => { if (e != E) return; OnState(); StateChanged?.Invoke(); };
        E = e; restoredSession = -1;
    }

    /// <summary>Motoru baslatir (durmus motor yeniden baslatilamaz: yenisi kurulur).</summary>
    public void Start(bool preview = true)
    {
        if (Started) return;
        if (E.Stopped) New(preview); else E.PreviewOn = preview;
        Started = true;
        E.Start();
    }

    public void Stop()
    {
        if (!Started) return;
        Started = false;
        E.Stop();
    }

    // ---------------- yardimcilar ----------------
    public static double? N(JsonElement e, string k) => e.ValueKind == JsonValueKind.Object && e.TryGetProperty(k, out var v) && v.ValueKind == JsonValueKind.Number ? v.GetDouble() : null;
    public static bool F(JsonElement e, string k) => e.ValueKind == JsonValueKind.Object && e.TryGetProperty(k, out var v) && v.ValueKind == JsonValueKind.True;
    public static string Sx(JsonElement e, string k) => e.ValueKind == JsonValueKind.Object && e.TryGetProperty(k, out var v) && v.ValueKind == JsonValueKind.String ? v.GetString() : null;

    /// <summary>caps'teki bicimler: (w, h, fps), 4K'ya kadar, 60 ve 30 fps.</summary>
    public static List<(int w, int h, int fps)> Formats(JsonElement c)
    {
        var l = new List<(int, int, int)>();
        if (c.ValueKind == JsonValueKind.Object && c.TryGetProperty("formats", out var fm) && fm.ValueKind == JsonValueKind.Array)
            foreach (var f in fm.EnumerateArray())
            {
                int w = (int)(N(f, "w") ?? 0), h = (int)(N(f, "h") ?? 0), mx = (int)(N(f, "max_fps") ?? 0);
                if (w <= 0 || w > 3840) continue;
                foreach (var fps in new[] { 60, 30 }) if (mx >= fps && !l.Contains((w, h, fps))) l.Add((w, h, fps));
            }
        return l;
    }

    // sayisal telefon ayarlarinin gecerli araligi (arayuzdeki kaydiricilarla ayni)
    static (double lo, double hi)? Range(string k, JsonElement c) => k switch
    {
        "exposure_ns" => (N(c, "exp_min_ns") ?? 1e5, N(c, "exp_max_ns") ?? 1e8),
        "iso" => (N(c, "iso_min") ?? 25, N(c, "iso_max") ?? 3200),
        "ev" => (N(c, "ev_min") ?? -2, N(c, "ev_max") ?? 2),
        "zoom" => (N(c, "zoom_min") ?? 1, N(c, "zoom_max") ?? 5),
        "lens_position" or "blur_strength" => (0, 1),
        "kelvin" => (2500, 8000),
        "tint" => (-150, 150),
        "bitrate" => (5e6, 100e6),
        _ => null,
    };

    /// <summary>1 sn icinde tek yazim.</summary>
    void SaveSoon()
    {
        if (Interlocked.Exchange(ref saving, 1) == 1) return;
        Task.Delay(1000).ContinueWith(_ => { saving = 0; Cfg.I.Save(); });
    }

    /// <summary>Bekleyen yazim varsa hemen yazar.</summary>
    public void Flush() { if (Interlocked.Exchange(ref saving, 0) == 1) Cfg.I.Save(); }

    // ---------------- baglanti, goruntu, ayna ----------------
    /// <summary>null = degismez. Mod degisirse ya da Wi-Fi'da IP/kod degisirse baglanti yeniden kurulur.</summary>
    public void SetLink(string mode, string ip, string code)
    {
        var g = Cfg.I; bool modeCh = mode != null && mode != g.Mode, ch = modeCh;
        if (mode != null && mode != "wifi") g.Mode = mode;   // v1: Wi-Fi disabled
        if (ip != null && ip != g.Ip) { g.Ip = ip; ch = true; }
        if (code != null && code != g.Code) { g.Code = code; ch = true; }
        if (!ch) return;
        g.Save();
        if (Started && (modeCh || g.Mode == "wifi")) E.ApplyLink();
    }

    public void SetMirror(bool m) { E.SetMirror(m); Cfg.I.Mirror = m; Cfg.I.Save(); }

    public static void ApplyImg(JsonElement i)
    {
        var g = Cfg.I;
        g.Sharp = N(i, "sharp") ?? 0; g.Contrast = N(i, "contrast") ?? 0; g.Bright = N(i, "bright") ?? 0;
        g.Sat = N(i, "sat") ?? 0; g.Warm = N(i, "warm") ?? 0; g.Lut = Sx(i, "lut") ?? ""; g.LutStrength = N(i, "lut_strength") ?? 100;
        g.Save();
    }

    // ---------------- telefon ayarlarini sakla / geri yukle ----------------
    void OnState()
    {
        if (!E.HasCaps || !E.HasState) return;
        var s = E.State;
        if (restoredSession != E.Session) { restoredSession = E.Session; _ = RestorePhone(); }   // yeni baglanti: kayitli ayarlar yeniden gonderilir
        CapturePhone(s);
    }

    // telefonun son durumunu kaydet (telefondan yapilan degisiklikler de dahil); geri yukleme bitene kadar durur
    void CapturePhone(JsonElement s)
    {
        if (restoring || DateTime.UtcNow < settleUntil) return;
        bool ch = false;
        lock (Cfg.I)
        {
            var ph = Cfg.I.Phone;
            void Put(string k, JsonElement v) { if (!ph.TryGetValue(k, out var o) || o.GetRawText() != v.GetRawText()) { ph[k] = v.Clone(); ch = true; } }
            if (Sx(s, "camera") is { } cam) Put("camera", JsonSerializer.SerializeToElement(cam));
            if (N(s, "w") is { } w && w > 0) Put("format", JsonSerializer.SerializeToElement(new { w = (int)w, h = (int)(N(s, "h") ?? 0), fps = (int)Math.Round(N(s, "fps") ?? 30) }));
            string ae = Sx(s, "ae"), af = Sx(s, "af"), awb = Sx(s, "awb");
            foreach (var k in PhoneKeys)
            {
                if (!s.TryGetProperty(k, out var v) || v.ValueKind is JsonValueKind.Null or JsonValueKind.Undefined) continue;
                // otomatikteyken telefon surekli degisen deger bildirir: yalniz manuel degerler kaydedilir
                if ((k is "iso" or "exposure_ns") && ae != "manual") continue;
                if (k == "lens_position" && af != "manual") continue;
                if ((k is "kelvin" or "tint") && awb != "manual") continue;
                Put(k, v);
            }
        }
        if (ch) SaveSoon();
    }

    static bool Same(JsonElement a, JsonElement b)
    {
        if (a.ValueKind == JsonValueKind.Number && b.ValueKind == JsonValueKind.Number)
        { double x = a.GetDouble(), y = b.GetDouble(); return Math.Abs(x - y) <= 1e-3 * Math.Max(1, Math.Abs(x)); }
        return a.ValueKind == b.ValueKind && a.GetRawText() == b.GetRawText();
    }

    void Send(string k, object v) { Touch?.Invoke(k); E.Set(k, v); }

    // sira: kamera, kodek, bicim, bit hizi, sonra geri kalan; caps'in desteklemedigi ve telefonun zaten bildirdigi degerler atlanir
    async Task RestorePhone()
    {
        Dictionary<string, JsonElement> ph;
        lock (Cfg.I) ph = new(Cfg.I.Phone);
        if (ph.Count == 0) return;
        restoring = true;
        try
        {
            var c = E.Caps;
            string P(string k) => ph.TryGetValue(k, out var v) && v.ValueKind == JsonValueKind.String ? v.GetString() : null;
            bool Differs(string k) => ph.TryGetValue(k, out var v) && !(E.State.TryGetProperty(k, out var cur) && Same(v, cur));
            void Put(string k)
            {
                if (!Differs(k)) return;
                var v = ph[k];
                if (v.ValueKind == JsonValueKind.Number && Range(k, c) is var (lo, hi)) Send(k, Math.Clamp(v.GetDouble(), lo, hi));
                else Send(k, v);
            }

            var ids = new List<string>();
            if (c.TryGetProperty("cameras", out var cams) && cams.ValueKind == JsonValueKind.Array) foreach (var cm in cams.EnumerateArray()) ids.Add(Sx(cm, "id"));
            if (P("camera") is { } cam && ids.Contains(cam) && cam != Sx(E.State, "camera")) { Send("camera", cam); await Task.Delay(800); }

            bool hevcOk = false, anyCodec = c.TryGetProperty("codecs", out var cdc) && cdc.ValueKind == JsonValueKind.Array;
            if (anyCodec) foreach (var x in cdc.EnumerateArray()) if (x.GetString() == "hevc") hevcOk = true;
            if (P("codec") is { } cc && anyCodec && (cc != "hevc" || hevcOk) && cc != Sx(E.State, "codec")) { Send("codec", cc); await Task.Delay(900); }

            if (ph.TryGetValue("format", out var f) && f.ValueKind == JsonValueKind.Object)
            {
                int w = (int)(N(f, "w") ?? 0), h = (int)(N(f, "h") ?? 0), fps = (int)(N(f, "fps") ?? 0);
                bool hevcNow = Sx(E.State, "codec") == "hevc";
                int cw = (int)(N(E.State, "w") ?? 0), chh = (int)(N(E.State, "h") ?? 0), cf = (int)Math.Round(N(E.State, "fps") ?? 0);
                if (Formats(c).Contains((w, h, fps)) && (w <= 1920 || hevcNow) && (w, h, fps) != (cw, chh, cf)) { Send("format", f); await Task.Delay(600); }
            }
            Put("bitrate");

            if (P("ae") is { } ae && (ae == "auto" || F(c, "ae_custom")))
            {
                Put("ae");
                if (ae == "manual") { Put("iso"); Put("exposure_ns"); } else Put("ev");
            }
            if (P("af") is { } af && (af == "auto" || F(c, "af_lock") || F(c, "af_lens_position")))
            {
                Put("af");
                if (af == "manual" && F(c, "af_lens_position")) Put("lens_position");
            }
            if (P("awb") is { } awb && (awb != "manual" || F(c, "wb_gains")))
            {
                Put("awb");
                if (awb == "manual") { Put("kelvin"); Put("tint"); }
            }
            Put("zoom");
            if (F(c, "torch")) Put("torch");
            if (F(c, "portrait_blur")) { Put("portrait_blur"); Put("blur_strength"); }
            if (F(c, "auto_frame")) Put("auto_frame");
        }
        catch { }
        finally { settleUntil = DateTime.UtcNow.AddSeconds(2.5); restoring = false; }
    }

    // ---------------- ayar setleri (presets.json) ----------------
    static Dictionary<string, Dictionary<string, JsonElement>> ReadPre()
    {
        try { return JsonSerializer.Deserialize<Dictionary<string, Dictionary<string, JsonElement>>>(File.ReadAllText(PreFile)) ?? new(); }
        catch { return new(); }
    }

    static void WritePre(Dictionary<string, Dictionary<string, JsonElement>> d)
    {
        Directory.CreateDirectory(Path.GetDirectoryName(PreFile));
        File.WriteAllText(PreFile, JsonSerializer.Serialize(d, new JsonSerializerOptions { WriteIndented = true }));
    }

    public static List<string> Presets() => ReadPre().Keys.Order().ToList();

    /// <summary>Telefonun anlik durumu + ayna + goruntu ayarlari. Telefon durumu yoksa false.</summary>
    public bool SavePreset(string name)
    {
        name = name?.Trim() ?? "";
        if (name == "" || !E.HasState) return false;
        var s = E.State; var p = new Dictionary<string, JsonElement>();
        var cam = Sx(s, "camera");
        if (cam != null) p["camera"] = JsonSerializer.SerializeToElement(cam);
        p["format"] = JsonSerializer.SerializeToElement(new { w = (int)(N(s, "w") ?? 1920), h = (int)(N(s, "h") ?? 1080), fps = (int)Math.Round(N(s, "fps") ?? 30) });
        foreach (var k in PresetKeys) if (s.TryGetProperty(k, out var v)) p[k] = v.Clone();
        p["mirror"] = JsonSerializer.SerializeToElement(E.Mirror);
        var g = Cfg.I;
        p["img"] = JsonSerializer.SerializeToElement(new { sharp = g.Sharp, contrast = g.Contrast, bright = g.Bright, sat = g.Sat, warm = g.Warm, lut = g.Lut, lut_strength = g.LutStrength });
        var all = ReadPre(); all[name] = p; WritePre(all);
        g.Preset = name; g.Save();
        return true;
    }

    public bool DeletePreset(string name)
    {
        var all = ReadPre();
        if (!all.Remove(name?.Trim() ?? "")) return false;
        WritePre(all);
        Cfg.I.Preset = ""; Cfg.I.Save();
        return true;
    }

    /// <summary>Seti uygular: telefon ayarlari (bagliysa), goruntu ve ayna. Set yoksa false.</summary>
    public async Task<bool> LoadPreset(string name)
    {
        if (!ReadPre().TryGetValue(name ?? "", out var p)) return false;
        Cfg.I.Preset = name;
        object G(string k) => p.TryGetValue(k, out var v) ? v : null;
        string Gs(string k) => p.TryGetValue(k, out var v) && v.ValueKind == JsonValueKind.String ? v.GetString() : null;
        Touch?.Invoke("format");
        if (E.HasState && Gs("camera") is { } cam && cam != Sx(E.State, "camera")) { Send("camera", cam); await Task.Delay(800); }
        if (Gs("codec") is { } cc && E.HasState && cc != Sx(E.State, "codec")) { Send("codec", cc); await Task.Delay(900); }
        if (G("format") is { } f) { Send("format", f); await Task.Delay(600); }
        if (p.TryGetValue("img", out var img)) ApplyImg(img);
        foreach (var k in new[] { "bitrate", "zoom", "ev" }) if (G(k) is { } v) E.Set(k, v);
        if (Gs("ae") == "auto") E.Set("ae", "auto"); else { if (G("iso") is { } a) E.Set("iso", a); if (G("exposure_ns") is { } b) E.Set("exposure_ns", b); }
        if (Gs("af") == "auto") E.Set("af", "auto"); else if (G("lens_position") is { } l) E.Set("lens_position", l);
        var awb = Gs("awb");
        if (awb == "auto" || awb == "lock") E.Set("awb", awb); else { if (G("kelvin") is { } k2) E.Set("kelvin", k2); if (G("tint") is { } t2) E.Set("tint", t2); }
        if (G("torch") is { } tr) E.Set("torch", tr);
        if (p.TryGetValue("mirror", out var m)) SetMirror(m.ValueKind == JsonValueKind.True);
        Cfg.I.Save();
        Changed?.Invoke();
        return true;
    }
}
