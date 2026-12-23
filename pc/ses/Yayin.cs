using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json.Nodes;

namespace Ses;

/// <summary>
/// Yol 2 alıcı (docs/protocol-conch.md): yalnız USB (usbmux → aygıt 5310, 2 sn'de bir dener). Wi-Fi v1'de kapalı
/// (docs/SECURITY-DECISIONS.md #7, #13): PC hiçbir portu dinlemez. Deneme: SES_USB_DENE_PORT verilirse usbmux yerine
/// 127.0.0.1:<port>'a bağlanılır (yalnız geri döngü; tests/ses_dene.py). Okuma engelleyen soket çağrısı (döngüde bekleme
/// yok); paket tamponu bağlantı başına bir kez.
/// </summary>
sealed class Yayin
{
    readonly Oynatici oy;
    readonly int denePort = int.TryParse(Environment.GetEnvironmentVariable("SES_USB_DENE_PORT"), out var p) ? p : 0;
    Socket etkin;
    readonly List<(Socket s, string yol)> baglar = new();
    readonly ManualResetEvent dur = new(true);
    public volatile string Yol = "";          // etkin yol: "" | "usb"
    public volatile string Hata = "";         // kod: "bicim" (ses.js HATA çevirir)
    public long Paket;
    public bool Acik { get; private set; }
    public event Action Degisti;

    public Yayin(Oynatici o) { oy = o; }

    public string[] Bagli { get { lock (baglar) return baglar.Select(b => b.yol).Distinct().ToArray(); } }

    public void Ac()
    {
        if (Acik) return;
        Acik = true; dur.Reset(); Hata = "";
        new Thread(Usb) { IsBackground = true, Name = "ses-usb" }.Start();
    }

    public void Kapat()
    {
        if (!Acik) return;
        Acik = false; dur.Set();
        lock (baglar) foreach (var b in baglar) try { b.s.Dispose(); } catch { }
    }

    Socket Baglan()
    {
        if (denePort == 0) return Mux.Connect(5310);
        var s = new Socket(AddressFamily.InterNetwork, SocketType.Stream, ProtocolType.Tcp);
        try { s.Connect(IPAddress.Loopback, denePort); return s; } catch { s.Dispose(); throw; }
    }

    void Usb()
    {
        while (!dur.WaitOne(0))
        {
            Socket s = null;
            try { s = Baglan(); } catch { }
            if (s != null) Akis(s, "usb");   // bu iş parçacığında: akış bitince yeniden dener
            if (dur.WaitOne(denePort == 0 ? 2000 : 200)) break;
        }
    }

    bool Dogrula(string satir)   // USB: kablo yerel, yalnız biçim
    {
        try
        {
            var j = JsonNode.Parse(satir);
            if ((int?)j["v"] != 1 || (int?)j["sr"] != Oynatici.SR || (int?)j["ch"] != 2 || (string)j["fmt"] != "s16le") { Hata = "bicim"; return false; }
            return true;
        }
        catch { Hata = "bicim"; return false; }
    }

    static bool Oku(Socket s, Span<byte> b)
    {
        while (b.Length > 0) { int n = s.Receive(b); if (n <= 0) return false; b = b[n..]; }
        return true;
    }

    unsafe void Akis(Socket s, string yol)
    {
        s.NoDelay = true;
        try
        {
            var ilk = new byte[1024]; int n = 0;
            s.ReceiveTimeout = 5000;   // başlık satırı 5 sn içinde
            while (n < ilk.Length) { int r = s.Receive(ilk, n, 1, SocketFlags.None); if (r <= 0) throw new IOException(); if (ilk[n++] == '\n') break; }
            if (ilk[n - 1] != '\n' || !Dogrula(Encoding.UTF8.GetString(ilk, 0, n - 1))) { s.Dispose(); Degisti?.Invoke(); return; }
            s.ReceiveTimeout = 0;
            lock (baglar) baglar.Add((s, yol));
            Hata = "";
            Degisti?.Invoke();
            var bas = new byte[12];
            var veri = new byte[65536];
            fixed (byte* pv = veri)
                while (Acik && Oku(s, bas))
                {
                    int uz = (int)BinaryPrimitives.ReadUInt32LittleEndian(bas);
                    int pcm = uz - 8;
                    if (pcm < 0 || pcm > veri.Length || (pcm & 3) != 0) { Hata = "bicim"; break; }
                    if (!Oku(s, veri.AsSpan(0, pcm))) break;
                    if (etkin != s) { etkin = s; oy.Sifirla(); Yol = yol; Degisti?.Invoke(); }
                    oy.Yaz(pv, pcm);
                    Paket++;
                }
        }
        catch { }
        try { s.Dispose(); } catch { }
        lock (baglar) baglar.RemoveAll(b => b.s == s);
        if (Interlocked.CompareExchange(ref etkin, null, s) == s) Yol = "";
        Degisti?.Invoke();
    }
}
