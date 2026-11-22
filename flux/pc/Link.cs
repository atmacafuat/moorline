using System.Net;
using System.Net.Sockets;

namespace Flux;

/// <summary>Baglanti dongusu: USB'de telefon gorununce otomatik baglan, kopunca tekrar dene; VDD yalniz oturum boyunca masaustunde.</summary>
public sealed class Link
{
    public const int Port = 5200;
    const bool WifiEnabled = false;   // v1: Wi-Fi disabled, see docs/SECURITY-DECISIONS.md #7
    public volatile string Status = "Kapalı";
    public volatile string Via = "";
    public volatile bool Enabled;
    public Session Cur;
    volatile bool stop;
    string lastVdd;
    long pauseUntil;   // "Ayir" sonrasi yeniden baglanma yasagi (Environment.TickCount64)
    int authFails;

    public void Start() { new Thread(Loop) { IsBackground = true, Name = "flux-link" }.Start(); }

    public void Disconnect() { Enabled = false; Cur?.Close(); Status = "Kapalı"; }
    public void Connect() { Enabled = true; pauseUntil = 0; authFails = 0; Status = "Bekleniyor"; }

    /// <summary>"Ayir" (PC paneli ya da telefon): oturumu kapat, ekrani ayir, 10 sn yeniden baglanma.</summary>
    public void Ayir() { pauseUntil = Environment.TickCount64 + 10_000; Status = "Ayrıldı"; Cur?.Close(); }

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
            if (Environment.TickCount64 < pauseUntil) { Status = "Ayrıldı"; Thread.Sleep(300); continue; }
            Socket sock = null; string code;
            try
            {
                if (!WifiEnabled || Cfg.I.Mode == "usb")
                {
                    code = "usb"; Via = "USB";
                    try { sock = Mux.Connect(Port); }
                    catch (Mux.Err e) when (e.Code == -1) { Status = "iPhone bekleniyor"; Thread.Sleep(1000); continue; }
                    catch (Mux.Err) { Status = "Flux iPhone'da açık değil"; Thread.Sleep(1500); continue; }
                    catch (SocketException) { Status = "usbmuxd yok (iTunes/Apple Devices)"; Thread.Sleep(3000); continue; }
                }
                else
                {
                    code = Cfg.I.Code; Via = "Wi-Fi";
                    string ip = Cfg.I.Ip;
                    if (string.IsNullOrWhiteSpace(ip)) { Status = "Wi-Fi: telefon aranıyor"; ip = Discovery.FindAsync().GetAwaiter().GetResult(); }
                    if (ip == null) { Status = "Telefon bulunamadı, IP gir"; Thread.Sleep(1500); continue; }
                    sock = new Socket(AddressFamily.InterNetwork, SocketType.Stream, ProtocolType.Tcp) { NoDelay = true };
                    var ar = sock.BeginConnect(IPAddress.Parse(ip), Port, null, null);
                    if (!ar.AsyncWaitHandle.WaitOne(2500))
                    {
                        sock.Close(); Status = "Telefona ulaşılamıyor";
                        // kayitli IP eskimis olabilir (DHCP): yeniden ara, bulunursa guncelle
                        string found = Discovery.FindAsync().GetAwaiter().GetResult();
                        if (found != null && found != Cfg.I.Ip) { Cfg.I.Ip = found; Cfg.I.Save(); continue; }
                        Thread.Sleep(1500); continue;
                    }
                    sock.EndConnect(ar);
                }
                Status = "Bağlanıyor";
                var ses = new Session(); Cur = ses;
                new Thread(() => { while (Cur == ses && !ses.Live && sock.Connected) Thread.Sleep(100); if (ses.Live) Status = "Canlı"; }) { IsBackground = true }.Start();
                try { ses.Run(sock, code, Cfg.I); }
                // Tgt yeniden kurulumda bosalabilir; her durumda sanal ekrani ayir
                finally
                {
                    if (ses.Tgt?.Vdd == true) lastVdd = ses.Tgt.Device;
                    DetachVdd();
                    if (ses.Ayrildi) pauseUntil = Environment.TickCount64 + 10_000;
                    if (ses.Phone != "") authFails = 0;   // HELLO geldi: kod dogruydu
                }
                Status = Environment.TickCount64 < pauseUntil ? "Ayrıldı" : Enabled ? "Bağlantı koptu, yeniden deneniyor" : "Kapalı";
            }
            catch (AuthFailed)
            {
                // ust uste 3 red: telefonu kodla dovmeyi birak, yeni kod beklensin
                if (++authFails >= 3) { Enabled = false; authFails = 0; Status = "Kod yanlış, yeni kodu gir"; } else { Status = "Kod yanlış"; Thread.Sleep(2500); }
            }
            catch (Exception) when (Environment.TickCount64 < pauseUntil) { Status = "Ayrıldı"; }
            catch (Exception e) { Status = Enabled ? "Bağlantı hatası: " + e.Message : "Kapalı"; Thread.Sleep(1500); }
            finally { try { sock?.Dispose(); } catch { } }
        }
    }
}
