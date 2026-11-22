using System.Net;
using System.Net.Sockets;

namespace Flux;

/// <summary>Minimal mDNS: _flux._tcp PTR sorgusu, yanittaki ilk A kaydinin IP'si.</summary>
public static class Discovery
{
    public static async Task<string> FindAsync(int ms = 2500)
    {
        using var u = new UdpClient(new IPEndPoint(IPAddress.Any, 0));
        var q = new List<byte> { 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0 };
        foreach (var l in new[] { "_flux", "_tcp", "local" }) { q.Add((byte)l.Length); q.AddRange(System.Text.Encoding.ASCII.GetBytes(l)); }
        q.AddRange(new byte[] { 0, 0, 12, 0x80, 1 });   // PTR, IN + QU (unicast yanit)
        await u.SendAsync(q.ToArray(), q.Count, new IPEndPoint(IPAddress.Parse("224.0.0.251"), 5353));
        var end = DateTime.UtcNow.AddMilliseconds(ms);
        while (DateTime.UtcNow < end)
        {
            var t = u.ReceiveAsync();
            if (await Task.WhenAny(t, Task.Delay(end - DateTime.UtcNow)) != t) break;
            var ip = ParseA(t.Result.Buffer);
            if (ip != null) return ip;
        }
        return null;
    }

    static int Skip(byte[] b, int i)
    {
        while (i < b.Length) { int n = b[i]; if (n == 0) return i + 1; if ((n & 0xC0) == 0xC0) return i + 2; i += n + 1; }
        return i;
    }

    static string ParseA(byte[] b)
    {
        try
        {
            if (b.Length < 12) return null;
            int qd = b[4] << 8 | b[5], rr = (b[6] << 8 | b[7]) + (b[8] << 8 | b[9]) + (b[10] << 8 | b[11]), i = 12;
            for (int k = 0; k < qd; k++) i = Skip(b, i) + 4;
            for (int k = 0; k < rr; k++)
            {
                i = Skip(b, i);
                int type = b[i] << 8 | b[i + 1], rl = b[i + 8] << 8 | b[i + 9];
                if (type == 1 && rl == 4) return new IPAddress(b[(i + 10)..(i + 14)]).ToString();
                i += 10 + rl;
            }
        }
        catch { }
        return null;
    }
}
