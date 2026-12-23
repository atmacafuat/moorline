// yakalama_dene.py icin sahte ffmpeg: ekran yakalamaz. FX_KIP: nv | surucu | olu | kurtar | kayip. Her calisma FX_SAYAC dosyasina bir satir ekler.
using System;
using System.IO;
using System.Threading;
class YakalamaFixture {
    static int Main() {
        string sayac = Environment.GetEnvironmentVariable("FX_SAYAC"), kip = Environment.GetEnvironmentVariable("FX_KIP");
        File.AppendAllText(sayac, "x\n");
        if (kip == "nv") { Console.Error.WriteLine("[hevc_nvenc @ 0] Cannot load nvcuda.dll"); return 1; }
        if (kip == "surucu") { Console.Error.WriteLine("[hevc_nvenc @ 0] Driver does not support the required nvenc API version. Required: 13.0 Found: 12.1"); return 1; }
        if (kip == "olu") { Console.Error.WriteLine("[hevc_nvenc @ 0] ddagrab: AcquireNextFrame failed"); return 1; }
        // kurtar: 1-3. calisma 4 sn kare verip olur (masaustu erisimi kaybi), sonraki surekli verir; kayip: yalniz bir kez calisir, hedef sonra kaybolur
        bool ilkler = File.ReadAllLines(sayac).Length <= 3;
        Stream o = Console.OpenStandardOutput();
        o.Write(new byte[13], 0, 13);
        byte[] v = { 0x93, (byte)'h', (byte)'v', (byte)'c', (byte)'1', 0, 0, 0, 3, 0x26, 1, 0xAA };   // anahtar kare, tek NAL
        byte[] t = new byte[11 + v.Length + 4];
        t[0] = 9; t[3] = (byte)v.Length; Buffer.BlockCopy(v, 0, t, 11, v.Length);
        for (int i = 0; !ilkler || i < 80; i++) { o.Write(t, 0, t.Length); o.Flush(); Thread.Sleep(50); }
        return 1;
    }
}
