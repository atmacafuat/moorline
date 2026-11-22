# Göz TLS ucu (8787) için gelen kuralı: yalnız Özel ağ profili + yerel alt ağ (docs/SECURITY-DECISIONS.md #12).
# Yönetici PowerShell'de bir kez:  .\guvenlik_duvari.ps1        kaldırmak için:  .\guvenlik_duvari.ps1 -Kaldir
# Not: Windows'un ilk açılışta sorduğu Python izni (Ortak ağ dahil) varsa Windows Defender Güvenlik Duvarı'ndan kaldırın.
# Kumanda (8790) ve yerel uçlar (8788, Wake önizleme 8791) yalnız 127.0.0.1'i dinler, kural gerekmez.
param([switch]$Kaldir)
$ad = "Moorline Goz (TLS 8787)"
Get-NetFirewallRule -DisplayName $ad -ErrorAction SilentlyContinue | Remove-NetFirewallRule
if (-not $Kaldir) {
    New-NetFirewallRule -DisplayName $ad -Direction Inbound -Action Allow -Protocol TCP -LocalPort 8787 `
        -RemoteAddress LocalSubnet -Profile Private | Out-Null
    "Kural eklendi: $ad"
}
