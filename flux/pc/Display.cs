using System.Runtime.InteropServices;
using System.Text.RegularExpressions;

namespace Flux;

/// <summary>Bir monitor cikisi: DXGI (adapter, output) + masaustu dikdortgeni.</summary>
/// <param name="Rot">DXGI_MODE_ROTATION: 1 yok, 2 = 90, 3 = 180, 4 = 270 (ddagrab yuzeyi donmemis verir)</param>
public sealed record Target(string Device, string Name, string AName, int Adapter, int Output, int X, int Y, int W, int H, bool Vdd, int Rot = 1)
{
    public override string ToString() => $"{Device} '{Name}' adapter={Adapter}({AName}) output={Output} {W}x{H}@{X},{Y} rot={Rot}{(Vdd ? " [VDD]" : "")}";
}

public static unsafe class Display
{
    [DllImport("dxgi")] static extern int CreateDXGIFactory1(ref Guid riid, out IntPtr f);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern bool EnumDisplayDevices(string dev, uint i, ref DD d, uint flags);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsEx(string dev, ref DM dm, IntPtr hwnd, uint flags, IntPtr p);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsEx(string dev, IntPtr dm, IntPtr hwnd, uint flags, IntPtr p);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern bool EnumDisplaySettings(string dev, int mode, ref DM dm);

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct DD { public int cb; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Name; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string Str; public int Flags; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string Id; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string Key; }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct DM
    {
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Name;
        public ushort Spec, Drv, Size, Extra; public uint Fields;
        public int X, Y; public uint Orient, Fixed;
        public short Color, Dup, YRes, TT, Collate;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Form;
        public ushort Log; public uint Bits, W, H, Flags, Freq;
        public uint ICM, ICMInt, Media, Dither, R1, R2, PanW, PanH;
    }

    const uint DM_POS = 0x20, DM_W = 0x80000, DM_H = 0x100000, DM_FREQ = 0x400000;
    const uint CDS_UPDATEREGISTRY = 1, CDS_NORESET = 0x10000000;

    static readonly Regex VddRx = new("MTT|Virtual Display|VDD|IddCx", RegexOptions.IgnoreCase);

    public static List<Target> List()
    {
        var res = new List<Target>();
        var iid = new Guid("770aae78-f26f-4dba-a829-253c83d1b387");
        if (CreateDXGIFactory1(ref iid, out var f) != 0) return res;
        var buf = stackalloc byte[512];
        for (uint a = 0; ; a++)
        {
            IntPtr ad;
            if (((delegate* unmanaged<IntPtr, uint, IntPtr*, int>)(*(void***)f)[12])(f, a, &ad) != 0) break;
            ((delegate* unmanaged<IntPtr, byte*, int>)(*(void***)ad)[8])(ad, buf);
            string adesc = Marshal.PtrToStringUni((IntPtr)buf, 128).Split('\0')[0];
            for (uint o = 0; ; o++)
            {
                IntPtr op;
                if (((delegate* unmanaged<IntPtr, uint, IntPtr*, int>)(*(void***)ad)[7])(ad, o, &op) != 0) break;
                ((delegate* unmanaged<IntPtr, byte*, int>)(*(void***)op)[7])(op, buf);
                string dev = Marshal.PtrToStringUni((IntPtr)buf, 32).Split('\0')[0];
                int* r = (int*)(buf + 64);   // DXGI_OUTPUT_DESC: ad[64] RECT[16] Attached[4] Rotation[4]
                int rot = *(int*)(buf + 84);
                var d = new DD { cb = Marshal.SizeOf<DD>() };
                string mon = EnumDisplayDevices(dev, 0, ref d, 0) ? d.Str : "";
                string id = d.Id ?? "";
                bool vdd = VddRx.IsMatch(adesc + " " + mon + " " + id);
                res.Add(new Target(dev, mon, adesc, (int)a, (int)o, r[0], r[1], r[2] - r[0], r[3] - r[1], vdd, rot));
                ((delegate* unmanaged<IntPtr, uint>)(*(void***)op)[2])(op);
            }
            ((delegate* unmanaged<IntPtr, uint>)(*(void***)ad)[2])(ad);
        }
        ((delegate* unmanaged<IntPtr, uint>)(*(void***)f)[2])(f);
        return res;
    }

    /// <summary>Ayarda acikca secilen monitor (Cfg.Monitor); secilmediyse ya da takili degilse null.</summary>
    public static Target Bul(string aygit) => string.IsNullOrEmpty(aygit) ? null : List().FirstOrDefault(t => t.Device == aygit);

    [DllImport("user32")] static extern IntPtr OpenInputDesktop(uint f, bool miras, uint erisim);
    [DllImport("user32")] static extern bool CloseDesktop(IntPtr h);
    /// <summary>false: kilit ekrani ya da UAC onde, masaustu yakalanamaz.</summary>
    public static bool MasaustuAcik() { var h = OpenInputDesktop(0, false, 1); if (h == IntPtr.Zero) return false; CloseDesktop(h); return true; }

    /// <summary>VDD aygit adi (masaustunden ayrilmis olsa bile adapter listesinden).</summary>
    public static string VddDevice()
    {
        var d = new DD { cb = Marshal.SizeOf<DD>() };
        for (uint i = 0; EnumDisplayDevices(null, i, ref d, 0); i++, d = new DD { cb = Marshal.SizeOf<DD>() })
        {
            var m = new DD { cb = Marshal.SizeOf<DD>() };
            string mon = EnumDisplayDevices(d.Name, 0, ref m, 0) ? m.Str + " " + m.Id : "";
            if (VddRx.IsMatch(d.Str + " " + mon)) return d.Name;
        }
        return null;
    }

    /// <summary>Sanal ekranin masaustu konumu: 0 sol, 1 ust (birincile ortali), 2 sag. Diger monitorlerin kenarina dayanir (ust uste binmez).</summary>
    static (int x, int y) PosFor(string dev, int w, int h, int pos)
    {
        var o = List().Where(t => t.Device != dev).ToList();
        if (o.Count == 0) return (0, 0);
        var p = o.FirstOrDefault(t => t.X == 0 && t.Y == 0) ?? o[0];
        return pos switch
        {
            0 => (o.Min(t => t.X) - w, p.Y),
            1 => (p.X + (p.W - w) / 2, o.Min(t => t.Y) - h),
            _ => (o.Max(t => t.X + t.W), p.Y),
        };
    }

    const uint DM_ORIENT = 0x80;
    public static bool LastAttachDynamic;

    /// <summary>Monitoru masaustune ekler, cozunurlugu ve konumu ayarlar. rotate: yatay modu DMDO_90 ile dondur (w,h donmus boyut). Yonetici gerektirmez.</summary>
    public static bool Attach(string dev, int w, int h, int hz, int pos = 2, bool rotate = false)
    {
        var dm = new DM { Size = (ushort)Marshal.SizeOf<DM>() };
        EnumDisplaySettings(dev, -1, ref dm);
        var (x, y) = PosFor(dev, w, h, pos);
        dm.Size = (ushort)Marshal.SizeOf<DM>();
        dm.W = (uint)w; dm.H = (uint)h; dm.Freq = (uint)hz; dm.X = x; dm.Y = y; dm.Orient = rotate ? 1u : 0u;
        dm.Fields = DM_POS | DM_W | DM_H | DM_FREQ | DM_ORIENT;
        // once yalniz dinamik (kayit defterine yazmadan): Flux cokerse/oldurulurse yeniden baslatmada sanal ekran takili kalmaz
        if (ChangeDisplaySettingsEx(dev, ref dm, IntPtr.Zero, 0, IntPtr.Zero) == 0) { LastAttachDynamic = true; return true; }
        LastAttachDynamic = false;
        if (ChangeDisplaySettingsEx(dev, ref dm, IntPtr.Zero, CDS_UPDATEREGISTRY | CDS_NORESET, IntPtr.Zero) != 0) return false;
        return ChangeDisplaySettingsEx(null, IntPtr.Zero, IntPtr.Zero, 0, IntPtr.Zero) == 0;
    }

    /// <summary>Yalniz konumu degistir (mod ayni).</summary>
    public static void Place(string dev, int pos)
    {
        var t = List().FirstOrDefault(v => v.Device == dev); if (t == null) return;
        var dm = new DM { Size = (ushort)Marshal.SizeOf<DM>() };
        EnumDisplaySettings(dev, -1, ref dm);
        var (x, y) = PosFor(dev, t.W, t.H, pos);
        dm.Size = (ushort)Marshal.SizeOf<DM>(); dm.X = x; dm.Y = y; dm.Fields = DM_POS;
        if (ChangeDisplaySettingsEx(dev, ref dm, IntPtr.Zero, CDS_UPDATEREGISTRY | CDS_NORESET, IntPtr.Zero) == 0)
            ChangeDisplaySettingsEx(null, IntPtr.Zero, IntPtr.Zero, 0, IntPtr.Zero);
    }

    [DllImport("user32")] static extern int GetDisplayConfigBufferSizes(uint f, out uint np, out uint nm);
    [DllImport("user32")] static extern int QueryDisplayConfig(uint f, ref uint np, byte[] paths, ref uint nm, byte[] modes, IntPtr topo);
    [DllImport("user32")] static extern int DisplayConfigGetDeviceInfo(byte[] pkt);

    /// <summary>Monitorde Windows HDR (advanced color) acik mi. Yol: QueryDisplayConfig -> kaynak adi eslesen yolun hedefi -> GET_ADVANCED_COLOR_INFO.</summary>
    public static bool Hdr(string dev)
    {
        try
        {
            if (GetDisplayConfigBufferSizes(2, out var np, out var nm) != 0) return false;   // QDC_ONLY_ACTIVE_PATHS
            byte[] paths = new byte[np * 72], modes = new byte[nm * 64];   // DISPLAYCONFIG_PATH_INFO 72, MODE_INFO 64
            if (QueryDisplayConfig(2, ref np, paths, ref nm, modes, IntPtr.Zero) != 0) return false;
            for (int i = 0; i < np; i++)
            {
                // baslik: tur, boy, LUID adapterId (8), id; yolun kaynagi ofset 0, hedefi ofset 20
                var src = Pkt(1, 84, paths, i * 72);   // GET_SOURCE_NAME
                if (DisplayConfigGetDeviceInfo(src) != 0) continue;
                if (!string.Equals(System.Text.Encoding.Unicode.GetString(src, 20, 64).Split('\0')[0], dev, StringComparison.OrdinalIgnoreCase)) continue;
                var ac = Pkt(9, 32, paths, i * 72 + 20);   // GET_ADVANCED_COLOR_INFO
                return DisplayConfigGetDeviceInfo(ac) == 0 && (BitConverter.ToUInt32(ac, 20) & 2) != 0;   // bit1 = etkin
            }
        }
        catch { }
        return false;
    }

    static byte[] Pkt(int type, int size, byte[] paths, int o)
    {
        var b = new byte[size];
        BitConverter.TryWriteBytes(b.AsSpan(0), type); BitConverter.TryWriteBytes(b.AsSpan(4), size);
        Buffer.BlockCopy(paths, o, b, 8, 12);
        return b;
    }

    public static void Detach(string dev)
    {
        var dm = new DM { Size = (ushort)Marshal.SizeOf<DM>(), Fields = DM_POS | DM_W | DM_H };
        ChangeDisplaySettingsEx(dev, ref dm, IntPtr.Zero, CDS_UPDATEREGISTRY | CDS_NORESET, IntPtr.Zero);
        ChangeDisplaySettingsEx(null, IntPtr.Zero, IntPtr.Zero, 0, IntPtr.Zero);
        ClearMark();
    }

    /// <summary>%TEMP%\flux.canli: sanal ekran takiliyken durur. Flux oldurulurse kalir; Helm acilista gorurse "Flux --ayir" calistirir.</summary>
    static readonly string Mark = System.IO.Path.Combine(System.IO.Path.GetTempPath(), "flux.canli");
    public static void ClearMark() { try { System.IO.File.Delete(Mark); } catch { } }

    static Target WaitMode(string dev, int w, int h)
    {
        for (int i = 0; i < 40; i++)
        {
            var t = List().FirstOrDefault(x => x.Device == dev);
            if (t != null && t.W == w && t.H == h) return t;
            Thread.Sleep(100);
        }
        return null;
    }

    /// <summary>VDD'yi istenen modda masaustune ekler ve DXGI'da gorunmesini bekler. Dikey (w&lt;h) mod listede yoksa yatay mod DMDO_90 ile dondurulur.</summary>
    public static Target AttachVdd(int w, int h, int hz, int pos = 2)
    {
        string dev = VddDevice();
        if (dev == null) return null;
        try { System.IO.File.WriteAllText(Mark, dev); } catch { }   // takmadan once: yarida olunurse de iz kalsin
        var t = Attach(dev, w, h, hz, pos) ? WaitMode(dev, w, h) : null;
        if (t == null && w < h && Attach(dev, w, h, hz, pos, true)) t = WaitMode(dev, w, h);
        return t ?? List().FirstOrDefault(x => x.Device == dev);   // mod tutmadiysa takili haliyle (CONFIG gercek boyutu yollar)
    }
}
