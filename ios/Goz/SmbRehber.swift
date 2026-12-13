import SwiftUI
import UIKit

// Ayarlar › PC klasörleri: yalnız rehber (tasarım v3: karolu adres satırı, numaralı adım daireleri). PC'nin smb:// adresi + Dosyalar'ı aç + 3 adım; paylaşımı Windows yapar.
struct SmbRehber: View {
    @EnvironmentObject private var depo: Depo
    @Environment(\.openURL) private var ac
    @State private var kopyalandi = false

    // Bilinen PC adresi: bağlıysa bulucudaki, değilse eşleşmede saklı son host ("ip:port" → ip).
    private var ip: String {
        if let h = depo.taban?.host() { return h }
        guard let ilk = Kasa.kayit?.hosts.first else { return "" }
        return ilk.split(separator: ":").first.map(String.init) ?? ""
    }

    private var url: String { ip.isEmpty ? "" : "smb://\(ip)" }

    var body: some View {
        List {
            Section {
                adresSatiri
                dosyalarSatiri
            }
            Section {
                adim(1, simge: "folder", metin: "Dosyalar")
                adim(2, simge: "ellipsis.circle", metin: "… › Sunucuya Bağlan")
                adim(3, simge: "doc.on.clipboard", metin: "Adresi yapıştır")
            }
        }
        .listStyle(.insetGrouped)
        .zeminli()
        .animation(H.yay, value: kopyalandi)
        .navigationTitle("PC klasörleri")
        .navigationBarTitleDisplayMode(.inline)
    }

    private var adresSatiri: some View {
        Button {
            guard !url.isEmpty else { return }
            UIPasteboard.general.string = url
            kopyalandi = true
        } label: {
            HStack(spacing: 12) {
                Label {
                    Text(url.isEmpty ? "—" : url).font(F.sayi).foregroundStyle(T.murekkep).lineLimit(1)
                } icon: {
                    RenkKaro(simge: "link", renk: T.vurgu, boy: 30)
                }
                Spacer(minLength: 8)
                Image(systemName: kopyalandi ? "checkmark.circle.fill" : "doc.on.doc")
                    .foregroundStyle(kopyalandi ? T.yesil : T.vurguYazi)
                    .contentTransition(.symbolEffect(.replace))
            }
            .frame(minHeight: 44)
        }
        .disabled(url.isEmpty)
        .accessibilityLabel(Text("Kopyala"))
        .accessibilityValue(Text(verbatim: url))
    }

    private var dosyalarSatiri: some View {
        Button {
            if let u = URL(string: "shareddocuments://") { ac(u) }
        } label: {
            Label {
                Text("Dosyalar'ı aç").font(F.govde).foregroundStyle(T.vurguYazi)
            } icon: {
                RenkKaro(simge: "folder.fill", renk: T.vurgu, boy: 30)
            }
            .frame(minHeight: 44)
        }
    }

    private func adim(_ n: Int, simge: String, metin: String) -> some View {
        Label {
            Text(L(metin)).font(F.govde).foregroundStyle(T.murekkep)
        } icon: {
            Text("\(n)")
                .font(F.altKalin.monospacedDigit())
                .foregroundStyle(T.murekkep)
                .frame(width: 30, height: 30)
                .background(T.dolgu, in: Circle())
        }
        .badge(Text(Image(systemName: simge)))
        .frame(minHeight: 44)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("\(n) · \(L(metin))")
    }
}
