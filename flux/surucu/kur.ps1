# Flux sanal ekran surucusunu kurar (yonetici ister). Root\MttVDD aygiti yoksa olusturur.
if (-not ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole('Administrators')) {
    Start-Process powershell -Verb RunAs -Wait -ArgumentList "-NoProfile -ExecutionPolicy Bypass -File `"$PSCommandPath`""
    exit
}
$ErrorActionPreference = 'Stop'
$log = Join-Path $PSScriptRoot 'kur.log'
Start-Transcript $log -Force | Out-Null
try {
    New-Item -ItemType Directory -Force C:\VirtualDisplayDriver | Out-Null
    Copy-Item (Join-Path $PSScriptRoot 'vdd_settings.xml') C:\VirtualDisplayDriver\vdd_settings.xml -Force

    Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Dev {
  [StructLayout(LayoutKind.Sequential)] public struct SP_DEVINFO_DATA { public int cbSize; public Guid ClassGuid; public int DevInst; public IntPtr Reserved; }
  [DllImport("setupapi.dll", SetLastError=true)] static extern IntPtr SetupDiCreateDeviceInfoList(ref Guid g, IntPtr h);
  [DllImport("setupapi.dll", SetLastError=true, CharSet=CharSet.Unicode)] static extern bool SetupDiCreateDeviceInfoW(IntPtr s, string name, ref Guid g, string desc, IntPtr h, int flags, ref SP_DEVINFO_DATA d);
  [DllImport("setupapi.dll", SetLastError=true)] static extern bool SetupDiSetDeviceRegistryPropertyW(IntPtr s, ref SP_DEVINFO_DATA d, int prop, byte[] buf, int size);
  [DllImport("setupapi.dll", SetLastError=true)] static extern bool SetupDiCallClassInstaller(int fn, IntPtr s, ref SP_DEVINFO_DATA d);
  [DllImport("newdev.dll", SetLastError=true, CharSet=CharSet.Unicode)] static extern bool UpdateDriverForPlugAndPlayDevicesW(IntPtr h, string id, string inf, int flags, out bool reboot);
  public static bool Install(string inf, string hwid) {
    Guid display = new Guid("4d36e968-e325-11ce-bfc1-08002be10318");
    IntPtr set = SetupDiCreateDeviceInfoList(ref display, IntPtr.Zero);
    var d = new SP_DEVINFO_DATA { cbSize = Marshal.SizeOf(typeof(SP_DEVINFO_DATA)) };
    if (!SetupDiCreateDeviceInfoW(set, "Display", ref display, null, IntPtr.Zero, 1, ref d)) throw new Exception("create " + Marshal.GetLastWin32Error());
    byte[] id = System.Text.Encoding.Unicode.GetBytes(hwid + "\0\0");
    if (!SetupDiSetDeviceRegistryPropertyW(set, ref d, 1, id, id.Length)) throw new Exception("hwid " + Marshal.GetLastWin32Error());
    if (!SetupDiCallClassInstaller(0x19, set, ref d)) throw new Exception("register " + Marshal.GetLastWin32Error());
    bool reboot;
    if (!UpdateDriverForPlugAndPlayDevicesW(IntPtr.Zero, hwid, inf, 1, out reboot)) throw new Exception("driver " + Marshal.GetLastWin32Error());
    return reboot;
  }
}
'@
    $var = Get-PnpDevice -ErrorAction SilentlyContinue | Where-Object { $_.HardwareID -contains 'Root\MttVDD' }
    if ($var) {
        pnputil /add-driver (Join-Path $PSScriptRoot 'MttVDD.inf') /install | Out-Host
        "Aygit zaten vardi; surucu guncellendi."
    } else {
        $r = [Dev]::Install((Join-Path $PSScriptRoot 'MttVDD.inf'), 'Root\MttVDD')
        "Kuruldu. Yeniden baslatma gerekli: $r"
    }
    'TAMAM'
} catch { "HATA: $_" } finally { Stop-Transcript | Out-Null }
