using System.Net;
using System.Net.Sockets;

namespace Flux;

/// <summary>Baglanti dongusu: USB'de telefon gorununce otomatik baglan, kopunca tekrar dene; VDD yalniz oturum boyunca masaustunde.</summary>
public sealed class Link
{
    public const int Port = 5200;
    const bool WifiEnabled = false;   // v1: Wi-Fi disabled, see docs/SECURITY-DECISIONS.md #7
    /// <summary>Durum kodu; Helm sayfasi cevirir (ekran.js KOD), pencere kipi Metin() ile. "hata_" ile baslayan = hata.</summary>
    public volatile string Status = "kapali";
    /// <summary>Kalici hata: yeniden denenmez (null = yok).</summary>
    public volatile string Olum;
    Yeniden dene = new();
    public volatile string Via = "";
    public volatile bool Enabled;
    public Session Cur;
    volatile bool stop;
    string lastVdd;
    long pauseUntil;   // "Ayir" sonrasi yeniden baglanma yasagi (Environment.TickCount64)
    int authFails;

    public void Start() { new Thread(Loop) { IsBackground = true, Name = "flux-link" }.Start(); }

    public void Disconnect() { Enabled = false; Cur?.Close(); Status = "kapali"; }
    public void Connect() { Olum = null; dene = new(); Enabled = true; pauseUntil = 0; authFails = 0; Status = "bekliyor"; }

    /// <summary>"Ayir" (PC paneli ya da telefon): oturumu kapat, ekrani ayir, 10 sn yeniden baglanma.</summary>
    public void Ayir() { pauseUntil = Environment.TickCount64 + 10_000; Status = "ayrildi"; Cur?.Close(); }

    /// <summary>Pencere kipi icin Turkce metin.</summary>
    public static string Metin(string kod) => kod switch
    {
        "kapali" => "Kapalı",
        "bekliyor" => "Bekleniyor",
        "baglaniyor" => "Bağlanıyor",
        "ayrildi" => "Ayrıldı",
        "koptu" => "Bağlantı koptu, yeniden deneniyor",
        "iphone_yok" => "iPhone bekleniyor",
        "uygulama_kapali" => "Ekran iPhone'da açık değil",
        "telefon_araniyor" => "Wi-Fi: telefon aranıyor",
        "telefon_yok" => "Telefon bulunamadı, IP gir",
        "telefon_ulasilamiyor" => "Telefona ulaşılamıyor",
        "telefon_yanitsiz" => "Bağlantı hatası: telefon yanıt vermiyor",
        "hata_kod" => "Kod yanlış",
        "hata_kod_son" => "Kod yanlış, yeni kodu gir",
        "hata_usbmuxd" => "Apple Devices yok",
        "hata_sanal_ekran" => "Sanal ekran sürücüsü yok ya da kapalı",
        "hata_nvidia" => "NVIDIA ekran kartı gerekli",
        "hata_surucu" => "NVIDIA sürücüsünü güncelle",
        "hata_yakalama" => "Ekran yakalanamadı",
        _ => "Bağlantı hatası",
    };

    /// <summary>Uygulama kapanirken: oturumu bitir, sanal monitoru masaustunden ayir.</summary>
    public void Shutdown()
    {
        stop = true; Enabled = false; Cur?.Close();
        Thread.Sleep(150);
        DetachVdd();
    }

    void DetachVdd()
    {
        string d = lastVdd ?? Display.VddDevice();
        if (d != null) Display.Detach(d);
    }

    void Loop()
    {
        DetachVdd();   // acilista bos alan birakma
        while (!stop)
        {
            if (!Enabled) { Thread.Sleep(300); continue; }
            if (Environment.TickCount64 < pauseUntil) { Status = "ayrildi"; Thread.Sleep(300); continue; }
            Socket sock = null; string code; Session ses = null;
            try
            {
                if (!WifiEnabled || Cfg.I.Mode == "usb")
                {
                    code = "usb"; Via = "USB";
                    try { sock = Mux.Connect(Port); }
                    catch (Mux.Err e) when (e.Code == -1) { Status = "iphone_yok"; Thread.Sleep(1000); continue; }
                    catch (Mux.Err) { Status = "uygulama_kapali"; Thread.Sleep(1500); continue; }
                    catch (SocketException) { Status = "hata_usbmuxd"; Thread.Sleep(3000); continue; }
                }
                else
                {
                    code = Cfg.I.Code; Via = "Wi-Fi";
                    string ip = Cfg.I.Ip;
                    if (string.IsNullOrWhiteSpace(ip)) { Status = "telefon_araniyor"; ip = Discovery.FindAsync().GetAwaiter().GetResult(); }
                    if (ip == null) { Status = "telefon_yok"; Thread.Sleep(1500); continue; }
                    sock = new Socket(AddressFamily.InterNetwork, SocketType.Stream, ProtocolType.Tcp) { NoDelay = true };
                    var ar = sock.BeginConnect(IPAddress.Parse(ip), Port, null, null);
                    if (!ar.AsyncWaitHandle.WaitOne(2500))
                    {
                        sock.Close(); Status = "telefon_ulasilamiyor";
                        // kayitli IP eskimis olabilir (DHCP): yeniden ara, bulunursa guncelle
                        string found = Discovery.FindAsync().GetAwaiter().GetResult();
                        if (found != null && found != Cfg.I.Ip) { Cfg.I.Ip = found; Cfg.I.Save(); continue; }
                        Thread.Sleep(1500); continue;
                    }
                    sock.EndConnect(ar);
                }
                Status = "baglaniyor";   // "canli" yazilmaz: arayuz Session.Live'a bakar
                ses = new Session { Dene = dene }; Cur = ses;
                try { ses.Run(sock, code, Cfg.I); }
                // Tgt yeniden kurulumda bosalabilir; her durumda sanal ekrani ayir
                finally
                {
                    if (ses.Tgt?.Vdd == true) lastVdd = ses.Tgt.Device;
                    DetachVdd();
                    if (ses.Ayrildi) pauseUntil = Environment.TickCount64 + 10_000;
                    if (ses.Phone != "") authFails = 0;   // HELLO geldi: kod dogruydu
                }
            }
            catch (AuthFailed)
            {
                // ust uste 3 red: telefonu kodla dovmeyi birak, yeni kod beklensin
                if (++authFails >= 3) { Enabled = false; authFails = 0; Status = "hata_kod_son"; } else { Status = "hata_kod"; Thread.Sleep(2500); }
            }
            catch (Exception) when (Environment.TickCount64 < pauseUntil) { Status = "ayrildi"; }
            catch (Exception e)
            {
                if (!Enabled) { Status = "kapali"; continue; }
                var d = e as DurumHata;
                int ms = 1500;
                if (d?.Son == true) ms = -1;
                else if (d?.Kod.StartsWith("hata_") == true && Display.MasaustuAcik()) ms = dene.Sonraki(false);
                Status = d?.Kod ?? (ses?.Phone is null or "" ? "hata_baglanti" : "koptu");
                if (ms < 0) { Enabled = false; Olum = Status; } else Thread.Sleep(ms);
            }
            finally { try { sock?.Dispose(); } catch { } }
        }
    }
}
