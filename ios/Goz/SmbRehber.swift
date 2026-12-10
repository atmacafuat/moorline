import SwiftUI
import UIKit

// Ayarlar › PC klasörleri: yalnız rehber. PC'nin smb:// adresi + Dosyalar'ı aç + 3 adım; paylaşımı Windows yapar.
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
                    Text(url.isEmpty ? "—" : url).font(F.kod).lineLimit(1)
                } icon: {
                    Image(systemName: "link")
                }
                Spacer(minLength: 8)
                Image(systemName: kopyalandi ? "checkmark" : "doc.on.doc")
                    .foregroundStyle(kopyalandi ? T.yesil : T.gumus)
            }
            .frame(minHeight: 44)
        }
        .disabled(url.isEmpty)
        .accessibilityLabel(Text("Kopyala"))
    }

    private var dosyalarSatiri: some View {
        Button {
            if let u = URL(string: "shareddocuments://") { ac(u) }
        } label: {
            Label("Dosyalar'ı aç", systemImage: "folder")
                .frame(minHeight: 44)
        }
    }

    private func adim(_ n: Int, simge: String, metin: String) -> some View {
        Label {
            Text("\(n) · \(L(metin))")
        } icon: {
            Image(systemName: simge)
        }
        .frame(minHeight: 44)
    }
}
