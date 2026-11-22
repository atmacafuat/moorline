using System.Buffers.Binary;
using System.Diagnostics;
using System.IO;
using System.Net.Sockets;
using System.Security.Cryptography;
using System.Text;

namespace Flux;

public static class Wire
{
    public const byte Auth = 0, Hello = 1, Config = 2, Handshake = 3, Video = 0x10, Ack = 0x11, Settings = 0x30, Stats = 0x31, Ping = 0x7F;
    public const uint DirPcTel = 1, DirTelPc = 2;
    static readonly double Tick = 1e6 / Stopwatch.Frequency;
    public static long NowUs => (long)(Stopwatch.GetTimestamp() * Tick);

    /// <summary>Acik: [u32 len][u8 tur][yuk]. Sifreli (c != null): [u32 len][GCM(tur+yuk)][etiket 16], len = 1+yuk+16, AAD = len baytlari.</summary>
    public static void Send(Socket s, object wlock, byte type, ReadOnlySpan<byte> a, ReadOnlySpan<byte> b = default, Sec c = null)
    {
        int tag = c == null ? 0 : Sec.Tag;
        var buf = new byte[5 + a.Length + b.Length + tag];
        BinaryPrimitives.WriteUInt32BigEndian(buf, (uint)(1 + a.Length + b.Length + tag));
        buf[4] = type; a.CopyTo(buf.AsSpan(5)); b.CopyTo(buf.AsSpan(5 + a.Length));
        // sayac gonderim sirasiyla ayni kilit altinda artar: nonce sirasi = teldeki sira
        lock (wlock) { c?.Seal(buf); int o = 0; while (o < buf.Length) o += s.Send(buf, o, buf.Length - o, SocketFlags.None); }
    }

    public static (byte type, byte[] data) Read(Socket s, Sec c = null)
    {
        var h = Recv(s, c == null ? 5 : 4);
        uint len = BinaryPrimitives.ReadUInt32BigEndian(h);
        if (len < (c == null ? 1 : 1 + Sec.Tag) || len > 1 << 24) throw new IOException("bozuk cerceve");
        if (c == null) return (h[4], Recv(s, (int)len - 1));
        var body = Recv(s, (int)len);
        var p = c.Open(h, body);
        return (p[0], p[1..].ToArray());
    }

    static byte[] Recv(Socket s, int n)
    {
        var b = new byte[n]; int o = 0;
        while (o < n) { int r = s.Receive(b, o, n - o, SocketFlags.None); if (r <= 0) throw new IOException("baglanti kapandi"); o += r; }
        return b;
    }

    public static byte[] U64(long v) { var b = new byte[8]; BinaryPrimitives.WriteInt64BigEndian(b, v); return b; }

    // ---- Wi-Fi el sikismasi (PROTOKOL.md "Sifreleme") ----

    static readonly byte[] Info = Encoding.ASCII.GetBytes("flux v1");

    /// <summary>x963 (0x04||X||Y, 65 bayt) acik anahtar.</summary>
    public static byte[] Pub(ECDiffieHellman ec)
    {
        var q = ec.ExportParameters(false).Q;
        return [4, .. q.X, .. q.Y];
    }

    /// <summary>ECDH -> HKDF-SHA256(salt = pcPub||telPub, info "flux v1") -> pc->tel, tel->pc, onay anahtari (32'ser).</summary>
    public static (byte[] pcTel, byte[] telPc, byte[] confirm) Derive(ECDiffieHellman mine, byte[] peerPub, byte[] transcript)
    {
        if (peerPub.Length != 65 || peerPub[0] != 4) throw new IOException("gecersiz acik anahtar");
        byte[] z;
        try
        {
            using var peer = ECDiffieHellman.Create(new ECParameters { Curve = ECCurve.NamedCurves.nistP256, Q = new ECPoint { X = peerPub[1..33], Y = peerPub[33..65] } });
            z = mine.DeriveRawSecretAgreement(peer.PublicKey);   // x koordinati, CryptoKit SharedSecret ile ayni
        }
        catch (CryptographicException) { throw new IOException("gecersiz acik anahtar"); }
        var k = HKDF.DeriveKey(HashAlgorithmName.SHA256, z, 96, transcript, Info);
        CryptographicOperations.ZeroMemory(z);
        return (k[..32], k[32..64], k[64..]);
    }

    /// <summary>HMAC-SHA256(anahtar = onay||kod, mesaj = etiket||parcalar).</summary>
    public static byte[] Mac(byte[] confirm, string code, string label, params byte[][] parts)
    {
        byte[] key = [.. confirm, .. Encoding.ASCII.GetBytes(code)];
        var m = new List<byte>(Encoding.ASCII.GetBytes(label));
        foreach (var p in parts) m.AddRange(p);
        return HMACSHA256.HashData(key, m.ToArray());
    }

    /// <summary>
    /// PC tarafi: HANDSHAKE (pcPub) -> (telPub, Ctel) ; AUTH(Ppc) -> AUTH(r) ; Ctel'i dogrula.
    /// Telefon kodu bilmeden Ctel'e baglandigi icin sahte telefon oturumu tamamlayamaz; kod telde dogrulanir (kilit orada).
    /// </summary>
    public static Sec PcHandshake(Socket s, object wl, string code)
    {
        using var ec = ECDiffieHellman.Create(ECCurve.NamedCurves.nistP256);
        var pcPub = Pub(ec);
        Send(s, wl, Handshake, pcPub);
        (byte t, byte[] d) f;
        try { f = Read(s); }
        catch (SocketException e) when (e.SocketErrorCode == SocketError.TimedOut) { throw new IOException("telefon yanıt vermedi"); }
        catch (Exception e) when (e is IOException or SocketException) { throw new IOException("telefondaki Flux eski (şifreleme yok), güncelleyin"); }
        if (f.t != Handshake || f.d.Length != 65 + 32) throw new IOException("telefondaki Flux eski (şifreleme yok), güncelleyin");
        var telPub = f.d[..65]; var ctel = f.d[65..];
        byte[] tr = [.. pcPub, .. telPub];
        var (pcTel, telPc, confirm) = Derive(ec, telPub, tr);
        Send(s, wl, Auth, Mac(confirm, code, "pc", tr));
        try { f = Read(s); }
        catch (SocketException e) when (e.SocketErrorCode == SocketError.TimedOut) { throw new IOException("telefon yanıt vermedi"); }
        catch (Exception e) when (e is IOException or SocketException) { throw new AuthFailed(); }   // telefon Ppc'yi reddetti
        if (f.t != Auth || f.d.Length != 32 || !CryptographicOperations.FixedTimeEquals(Mac(confirm, code, "tel", tr, f.d), ctel))
            throw new IOException("telefon kimliği doğrulanamadı");
        return new Sec(pcTel, telPc, DirPcTel, DirTelPc);
    }
}

/// <summary>Iki yonlu AES-256-GCM. Nonce = yon (u32 BE) + sayac (u64 BE), her cerceve +1; tekrar yok (anahtarlar oturumluk).</summary>
public sealed class Sec : IDisposable
{
    public const int Tag = 16;
    readonly AesGcm tx, rx;
    readonly uint txDir, rxDir;
    ulong txN, rxN;

    public Sec(byte[] txKey, byte[] rxKey, uint txDir, uint rxDir)
    {
        tx = new AesGcm(txKey, Tag); rx = new AesGcm(rxKey, Tag); this.txDir = txDir; this.rxDir = rxDir;
        CryptographicOperations.ZeroMemory(txKey); CryptographicOperations.ZeroMemory(rxKey);
    }

    static void Nonce(Span<byte> n, uint dir, ulong ctr) { BinaryPrimitives.WriteUInt32BigEndian(n, dir); BinaryPrimitives.WriteUInt64BigEndian(n[4..], ctr); }

    /// <summary>f = [len 4][duz][etiket bos 16]; yerinde sifreler. Cagiran yazma kilidini tutar.</summary>
    public void Seal(Span<byte> f)
    {
        Span<byte> n = stackalloc byte[12]; Nonce(n, txDir, txN++);
        var p = f[4..^Tag];
        tx.Encrypt(n, p, p, f[^Tag..], f[..4]);
    }

    /// <summary>body = [sifreli][etiket]; yerinde acar, duz kismi dondurur. Tek okuyucu thread.</summary>
    public Span<byte> Open(ReadOnlySpan<byte> hdr, Span<byte> body)
    {
        Span<byte> n = stackalloc byte[12]; Nonce(n, rxDir, rxN++);
        var c = body[..^Tag];
        try { rx.Decrypt(n, c, body[^Tag..], c, hdr); }
        catch (CryptographicException) { throw new IOException("sifreli cerceve dogrulanamadi"); }
        return c;
    }

    public void Dispose() { tx.Dispose(); rx.Dispose(); }
}
