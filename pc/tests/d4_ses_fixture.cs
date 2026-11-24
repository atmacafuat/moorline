// Yalnız köprü sözleşmesi fixture'ı: ses çalmaz, pencere açmaz, Python çağırmaz.
using System;
using System.IO;
using System.Text;
using System.Text.RegularExpressions;
class D4SesFixture {
    static void Main(string[] args) {
        Console.InputEncoding = new UTF8Encoding(false);
        Console.OutputEncoding = new UTF8Encoding(false);
        Console.WriteLine("{\"tur\":\"merhaba\",\"surum\":1}");
        Console.Out.Flush();
        string line;
        while ((line = Console.ReadLine()) != null) {
            File.AppendAllText(Environment.GetEnvironmentVariable("D4_KOMUT_LOG"), line + "\n", new UTF8Encoding(false));
            if (Regex.IsMatch(line, "\"komut\"\\s*:\\s*\"cik\"")) break;
        }
    }
}
