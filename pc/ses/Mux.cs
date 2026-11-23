using System.Buffers.Binary;
using System.Globalization;
using System.IO;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Xml;
using System.Xml.Linq;

namespace Ses;

public static class Mux
{
    public class Err(int code) : Exception("usbmux " + code) { public int Code = code; }
    static int tag;

    static Socket Open()
    {
        var s = new Socket(AddressFamily.InterNetwork, SocketType.Stream, ProtocolType.Tcp) { NoDelay = true };
        try { s.Connect(IPAddress.Loopback, 27015); } catch { s.Dispose(); throw; }
        return s;
    }

    static byte[] Recv(Socket s, int n)
    {
        var b = new byte[n]; int o = 0;
        while (o < n) { int r = s.Receive(b, o, n - o, SocketFlags.None); if (r <= 0) throw new IOException("usbmuxd kapandi"); o += r; }
        return b;
    }

    static object Parse(XElement e) => e.Name.LocalName switch
    {
        "dict" => Dict(e),
        "array" => e.Elements().Select(Parse).ToList(),
        "integer" => long.Parse(e.Value, CultureInfo.InvariantCulture),
        "true" => true,
        "false" => false,
        _ => e.Value,
    };

    static Dictionary<string, object> Dict(XElement d)
    {
        var r = new Dictionary<string, object>(); var k = d.Elements().ToList();
        for (int i = 0; i + 1 < k.Count; i += 2) r[k[i].Value] = Parse(k[i + 1]);
        return r;
    }

    static Dictionary<string, object> Rpc(Socket s, Dictionary<string, object> req)
    {
        var dict = new XElement("dict");
        foreach (var kv in req) dict.Add(new XElement("key", kv.Key), new XElement(kv.Value is string ? "string" : "integer", kv.Value));
        var doc = new XDocument(new XDeclaration("1.0", "UTF-8", null),
            new XDocumentType("plist", "-//Apple//DTD PLIST 1.0//EN", "http://www.apple.com/DTDs/PropertyList-1.0.dtd", null),
            new XElement("plist", new XAttribute("version", "1.0"), dict));
        var body = Encoding.UTF8.GetBytes(doc.Declaration + "\n" + doc.DocumentType + doc.Root);
        var h = new byte[16];
        BinaryPrimitives.WriteUInt32LittleEndian(h.AsSpan(0), (uint)(16 + body.Length));
        BinaryPrimitives.WriteUInt32LittleEndian(h.AsSpan(4), 1);
        BinaryPrimitives.WriteUInt32LittleEndian(h.AsSpan(8), 8);
        BinaryPrimitives.WriteUInt32LittleEndian(h.AsSpan(12), (uint)Interlocked.Increment(ref tag));
        s.Send(h); s.Send(body);
        var rh = Recv(s, 16);
        var rb = Recv(s, (int)BinaryPrimitives.ReadUInt32LittleEndian(rh) - 16);
        using var xr = XmlReader.Create(new StringReader(Encoding.UTF8.GetString(rb)), new XmlReaderSettings { DtdProcessing = DtdProcessing.Ignore });
        return Dict(XDocument.Load(xr).Root.Element("dict"));
    }

    static Dictionary<string, object> Req(string type) => new() { ["MessageType"] = type, ["ClientVersionString"] = "helm-ses", ["ProgName"] = "helm-ses" };

    /// <summary>DeviceID of the USB entry (the phone is often also listed as Network, which fails with Result 2).</summary>
    static long? UsbDevice()
    {
        using var s = Open();
        var r = Rpc(s, Req("ListDevices"));
        if (r.TryGetValue("DeviceList", out var l))
            foreach (Dictionary<string, object> d in (List<object>)l)
                if (d.TryGetValue("Properties", out var p) && ((Dictionary<string, object>)p).GetValueOrDefault("ConnectionType") as string == "USB")
                    return (long)d["DeviceID"];
        return null;
    }

    /// <summary>Returns a raw tunnel socket to the given phone port. Err(-1) = no USB phone.</summary>
    public static Socket Connect(int port)
    {
        long id = UsbDevice() ?? throw new Err(-1);
        var s = Open();
        try
        {
            var q = Req("Connect"); q["DeviceID"] = id; q["PortNumber"] = (long)(((port & 0xff) << 8) | (port >> 8));
            int n = (int)(long)Rpc(s, q)["Number"];
            if (n != 0) throw new Err(n);
            return s;
        }
        catch { s.Dispose(); throw; }
    }
}
