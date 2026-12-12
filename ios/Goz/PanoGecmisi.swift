import SwiftUI
import UIKit

// PC sekmesi araç çubuğu: PC pano geçmişi (GET /telefon/pano/gecmis; PC'de cihaz başına "pano" izni).
// PC son 20 metin kopyasını yalnız bellekte tutar; parola yöneticisi kopyaları listeye girmez. Dokun = telefona kopyala.
struct PanoOgesi: Decodable, Identifiable {
    let id: Int
    let metin: String
    let zaman: Double
}

private struct PanoListesi: Decodable { let ogeler: [PanoOgesi] }

/// Sheet açılışındaki adres: k.taban sonradan nil olsa da açık sayfa boşalmaz.
private struct PanoAdresi: Identifiable {
    let url: URL
    var id: URL { url }
}

@MainActor
struct PanoDugmesi: ToolbarContent {
    @ObservedObject var k: Kumanda
    @State private var acik: PanoAdresi?

    var body: some ToolbarContent {
        ToolbarItem(placement: .topBarTrailing) {
            Button {
                acik = k.taban.map(PanoAdresi.init)
            } label: {
                Label("Pano", systemImage: "list.clipboard")
            }
            .frame(minWidth: 44, minHeight: 44)
            .disabled(k.taban == nil || Demo.acik)
            .sheet(item: $acik) { a in
                PanoGecmisi(taban: a.url)
            }
        }
    }
}

@MainActor
struct PanoGecmisi: View {
    let taban: URL
    @Environment(\.dismiss) private var kapat
    @State private var ogeler: [PanoOgesi]?
    @State private var izinYok = false
    @State private var hata = false
    @State private var kopyalanan: Int?

    var body: some View {
        NavigationStack {
            icerik
                .navigationTitle("Pano")
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .topBarTrailing) {
                        Button { kapat() } label: { Label("Kapat", systemImage: "xmark") }
                            .frame(minWidth: 44, minHeight: 44)
                    }
                }
                .task { await yukle() }
                .refreshable { await yukle() }
        }
    }

    @ViewBuilder private var icerik: some View {
        if izinYok {
            ContentUnavailableView("Pano izni kapalı", systemImage: "lock", description: Text("PC › Cihazlar"))
        } else if let ogeler, !ogeler.isEmpty {
            List(ogeler) { o in satir(o) }
        } else if ogeler == nil, !hata {
            ProgressView()
        } else {
            ContentUnavailableView(hata ? "PC'ye ulaşılamadı" : "Pano boş",
                                   systemImage: hata ? "wifi.exclamationmark" : "clipboard")
        }
    }

    private func satir(_ o: PanoOgesi) -> some View {
        let simge: String = kopyalanan == o.id ? "checkmark" : "doc.on.doc"
        return Button {
            kopyala(o)
        } label: {
            HStack(spacing: 12) {
                etiket(o)
                Image(systemName: simge).foregroundStyle(.secondary)
            }
            .frame(minHeight: 44)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(Text(o.metin))
        .accessibilityHint(Text("Telefona kopyala"))
    }

    private func etiket(_ o: PanoOgesi) -> some View {
        let zaman: Date = Date(timeIntervalSince1970: o.zaman)
        return VStack(alignment: .leading, spacing: 2) {
            Text(o.metin).lineLimit(3)
            Text(zaman, style: .relative).font(.caption).foregroundStyle(.secondary)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func kopyala(_ o: PanoOgesi) {
        Telefon.ortak.panoyaYaz(o.metin)   // eşitleme bunu yeni kopya sanıp PC'ye geri yollamasın
        kopyalanan = o.id
        UINotificationFeedbackGenerator().notificationOccurred(.success)
    }

    private func yukle() async {
        var r = Gonderici.istek("telefon/pano/gecmis", taban)
        r.timeoutInterval = 4
        guard let (d, y) = try? await Gonderici.oturum.data(for: r), let h = y as? HTTPURLResponse else {
            hata = true
            return
        }
        izinYok = h.statusCode == 403
        if h.statusCode == 200, let l = try? JSONDecoder().decode(PanoListesi.self, from: d) {
            ogeler = l.ogeler
            hata = false
        } else {
            hata = !izinYok
        }
    }
}
