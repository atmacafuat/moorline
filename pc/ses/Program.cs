using System.Collections.Concurrent;
using System.Diagnostics;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace Ses;

/// <summary>
/// ses.exe --headless: pencere yok, stdin/stdout satır başına JSON (Flux/Odak kalıbı).
/// giriş: {"komut":"yol","yol":"kapali|bt|yayin"} {"komut":"bt_liste"} {"komut":"bt_baglan","id":..} {"komut":"bt_kes"}
///        {"komut":"bt_oto","v":bool} {"komut":"seviye","v":0..1} {"komut":"sessiz","v":bool} {"komut":"denge","v":-1..1}
///        {"komut":"tampon","ms":10..200} {"komut":"kisayol","v":bool} {"komut":"cik"}; stdin EOF = cik.
/// Yalnız Conch'un kendi sesi değişir: başka uygulama, uç nokta ya da ana ses seviyesine dokunulmaz.
/// çıkış: {"tur":"merhaba","surum":1} ; değişince / akış varken 2/sn {"tur":"durum",..} ; {"tur":"olay","ad":"bt_liste",..} ;
///        {"tur":"hata","mesaj":..}. Kapalıyken hiçbir iş parçacığı uyanmaz (olay beklemesi).
/// </summary>
static class Program
{
    static readonly BlockingCollection<string> cikis = new(256);
    static readonly AutoResetEvent uyar = new(false);
    static Oynatici oy;
    static Yayin yayin;
    static Bt bt;
    static string yol = "kapali";
    static float seviye = 1;
    static bool sessiz;
    static float denge;
    static int kisaNo;   // kısayol basış sayısı: arayüz yalnız bu artınca seviye/sessizi kaydeder
    static int btSes;
    static long bitti;   // akış bitiş zamanı (grafı 3 sn sonra durdur)

    static void Yaz(object o) { try { cikis.TryAdd(JsonSerializer.Serialize(o)); } catch { } }
    static void Hata(string m) => Yaz(new { tur = "hata", mesaj = m });

    [MTAThread]
    static int Main(string[] args)
    {
        if (!args.Contains("--headless")) return 2;   // pencereli kip yok
        var stdout = new StreamWriter(Console.OpenStandardOutput(), new UTF8Encoding(false)) { AutoFlush = true };
        var yazici = new Thread(() => { try { foreach (var l in cikis.GetConsumingEnumerable()) stdout.WriteLine(l); } catch { } }) { IsBackground = true, Name = "ses-out" };
        yazici.Start();
        oy = new Oynatici();
        yayin = new Yayin(oy);
        bt = new Bt();
        yayin.Degisti += () => uyar.Set();
        bt.Degisti += () => uyar.Set();
        Yaz(new { tur = "merhaba", surum = 1 });
        Kisayol.Ayarla(Environment.GetEnvironmentVariable("SES_KISAYOL") != "0", Kisa);
        new Thread(DurumDongu) { IsBackground = true, Name = "ses-durum" }.Start();

        var stdin = new StreamReader(Console.OpenStandardInput(), new UTF8Encoding(false));
        string satir;
        while ((satir = stdin.ReadLine()) != null)
        {
            if (satir.Trim() == "") continue;
            try { if (!Isle(JsonNode.Parse(satir))) break; }
            catch (Exception e) { Hata("gecersiz komut: " + e.Message); }
            uyar.Set();
        }
        Yolu("kapali");
        Kisayol.Ayarla(false, null);
        cikis.CompleteAdding();
        yazici.Join(1000);
        return 0;
    }

    static bool Isle(JsonNode j)
    {
        string k = (string)j?["komut"];
        switch (k)
        {
            case "yol": Yolu((string)j["yol"]); break;
            case "bt_liste":
                try { Yaz(new { tur = "olay", ad = "bt_liste", liste = Bt.Liste().GetAwaiter().GetResult().Select(c => new { c.id, c.ad }) }); }
                catch (Exception e) { Hata("bt_liste: " + e.Message); }
                break;
            case "bt_baglan":
                if (yol != "bt") Yolu("bt");
                _ = bt.Baglan((string)j["id"]); break;
            case "bt_kes": bt.Kes(); break;
            case "seviye": seviye = Math.Clamp((float?)j["v"] ?? 1, 0, 1); Uygula(); break;
            case "sessiz": sessiz = (bool?)j["v"] ?? false; Uygula(); break;
            case "denge": denge = Math.Clamp((float?)j["v"] ?? 0, -1, 1); Uygula(); break;
            case "bt_oto": bt.Oto = (bool?)j["v"] ?? true; break;
            case "kisayol": Kisayol.Ayarla((bool?)j["v"] ?? true, Kisa); break;
            case "tampon": oy.HedefMs = Math.Clamp((int?)j["ms"] ?? 40, 10, 200); break;
            case "cik": return false;
            default: Hata("bilinmeyen komut: " + k); break;
        }
        return true;
    }

    static void Yolu(string y)
    {
        if (y is not ("kapali" or "bt" or "yayin")) { Hata("yol: kapali|bt|yayin"); return; }
        if (y == yol) return;
        if (yol == "bt") { bt.Birak(); Seviye.Uygula(1, false, 1, 1); }   // kendi oturumumuzu nötre al (AudioGraph kazancı ayrı)
        if (yol == "yayin") { yayin.Kapat(); oy.Durdur(); }
        yol = y;
        if (y == "bt") { try { bt.Izle(); } catch (Exception e) { Hata("bt: " + e.Message); } }
        if (y == "yayin") yayin.Ac();
    }

    static void Uygula()
    {
        oy.Kazanc = sessiz ? 0 : seviye;
        (oy.SolK, oy.SagK) = Oynatici.Denge(denge);
        if (yol == "bt") btSes = Seviye.Uygula(seviye, sessiz, oy.SolK, oy.SagK);
    }

    static void Kisa(int id)   // kısayol iş parçacığından
    {
        kisaNo++;
        if (id == 1) sessiz = !sessiz;
        else seviye = Math.Clamp(MathF.Round((seviye + (id == 2 ? 0.05f : -0.05f)) * 20) / 20, 0, 1);
        if (id != 1 && sessiz) sessiz = false;
        Uygula(); uyar.Set();
    }

    static void DurumDongu()
    {
        string son = "";
        string btSon = "";
        var sw = Stopwatch.StartNew();
        TimeSpan cpu0 = Process.GetCurrentProcess().TotalProcessorTime; long t0 = 0; double cpu = 0;
        while (!cikis.IsAddingCompleted)
        {
            bool akis = yol == "yayin" && yayin.Yol != "";
            // yayın: akış başlayınca graf açılır, bitince 3 sn sonra kapanır (boştayken işlemci ~0)
            if (akis && !oy.Caliyor)
            {
                try { if (!oy.Baslat().GetAwaiter().GetResult()) Hata(oy.Hata); else Uygula(); }
                catch (Exception e) { oy.Hata = e.Message; Hata("oynatıcı: " + e.Message); }
            }
            if (akis) bitti = 0;
            else if (oy.Caliyor) { if (bitti == 0) bitti = sw.ElapsedMilliseconds; else if (sw.ElapsedMilliseconds - bitti > 3000) oy.Durdur(); }
            if (yol == "bt" && bt.Asama == "bagli" && btSon != bt.Secili) { btSon = bt.Secili; btSes = Seviye.Uygula(seviye, sessiz, oy.SolK, oy.SagK); }
            if (bt.Asama != "bagli") btSon = "";

            long t = sw.ElapsedMilliseconds;
            if (t - t0 >= 2000)
            {
                var c = Process.GetCurrentProcess().TotalProcessorTime;
                cpu = (c - cpu0).TotalMilliseconds / Math.Max(1, t - t0) * 100 / Environment.ProcessorCount;
                cpu0 = c; t0 = t;
            }
            string d;
            lock (bt.Cihazlar)
                d = JsonSerializer.Serialize(new
                {
                    tur = "durum", yol, seviye, sessiz, denge, kanal = new[] { oy.SolK, oy.SagK }, kisayol = Kisayol.Durum, kisa_no = kisaNo,
                    bt = new { asama = bt.Asama, oto = bt.Oto, id = bt.Secili, ad = bt.Cihazlar.GetValueOrDefault(bt.Secili, ""), hata = bt.Hata, ses_oturum = btSes,
                               cihazlar = bt.Cihazlar.Select(x => new { id = x.Key, ad = x.Value }) },
                    yayin = new
                    {
                        acik = yayin.Acik, link = yayin.Yol, bagli = yayin.Bagli, caliyor = oy.Caliyor,
                        tampon_ms = Math.Round(oy.OrtMs, 1), hedef_ms = oy.HedefMs, gecikme_ms = Math.Round(oy.OrtMs + oy.GrafGecikmeMs),
                        dusen = oy.Dusen, bosalma = oy.Bosalma, paket = yayin.Paket, oran = Math.Round(oy.Oran, 5),
                        hata = yayin.Hata != "" ? yayin.Hata : oy.Hata,
                    },
                    cpu = Math.Round(cpu, 2), gc = GC.CollectionCount(0),
                });
            if (d != son) { son = d; try { cikis.TryAdd(d); } catch { } }
            bool canli = akis || oy.Caliyor || bt.Asama == "bekliyor";
            uyar.WaitOne(canli ? 500 : Timeout.Infinite);
        }
    }
}
