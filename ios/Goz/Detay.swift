import SwiftUI

// İnceleme detayı (Fotoğraflar gibi): üstte kareler, altta okunur not. Geri bildirim alt araç çubuğunda,
// nadir eylemler ⋯ menüsünde.
struct Detay: View {
    @EnvironmentObject private var depo: Depo
    @Environment(\.accessibilityReduceMotion) private var az
    @Environment(\.dismiss) private var kapat
    let id: String
    @AppStorage(Koleksiyon.anahtar) private var kol = ""
    @State private var silSor = false
    @State private var tamam = 0
    @State private var soru = ""
    @State private var soruyor = false
    @State private var soruNot: String?
    @State private var projeSor = false
    @State private var isDurum = 0   // 0 boşta, 1 gidiyor, 2 eklendi, 3 gitmedi

    var body: some View {
        Group {
            if let inc = depo.bul(id) {
                icerik(inc)
            } else {
                Bos(simge: "eye.slash", ad: "Bulunamadı")
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background { T.zemin.ignoresSafeArea() }
        .navigationBarTitleDisplayMode(.inline)
        .toolbar(.hidden, for: .tabBar)
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) { yerImi }
            ToolbarItem(placement: .topBarTrailing) { menu }
            if let inc = depo.bul(id) {
                ToolbarItemGroup(placement: .bottomBar) {
                    ForEach(Geri.hepsi, id: \.tur) { g in
                        let sec = inc.geri == g.tur
                        Button { Task { await depo.geriVer(inc.id, sec ? "" : g.tur) } } label: {
                            Image(systemName: sec ? g.simge + ".fill" : g.simge)
                                .contentTransition(.symbolEffect(.replace))
                        }
                        .disabled(depo.taban == nil)
                        .accessibilityLabel(L(g.ad))
                        .accessibilityAddTraits(sec ? .isSelected : [])
                    }
                }
            }
        }
        .confirmationDialog("İnceleme silinsin mi?", isPresented: $silSor, titleVisibility: .visible) {
            Button("Sil", role: .destructive) { eylem("sil") }
        } message: {
            Text("PC'den de silinir.")
        }
        .sensoryFeedback(.success, trigger: tamam)
        .onAppear { depo.goruldu(id) }
    }

    // Koleksiyon: yalnız bu telefonda.
    private var yerImi: some View {
        let kayitli = Koleksiyon.kume(kol).contains(id)
        return Button { kol = Koleksiyon.degistir(kol, id) } label: {
            Image(systemName: kayitli ? "bookmark.fill" : "bookmark")
                .contentTransition(.symbolEffect(.replace))
        }
        .accessibilityLabel(kayitli ? L("Kayıttan çıkar") : L("Kaydet"))
    }

    // Paylaş/Aç + PC yönetimi (v10 /inceleme).
    private var menu: some View {
        let inc = depo.bul(id)
        let url = inc?.url.flatMap { URL(string: $0) }
        return Menu {
            if let url {
                ShareLink(item: url) { Label("Paylaş", systemImage: "square.and.arrow.up") }
                Link(destination: url) { Label("Aç", systemImage: "safari") }
            }
            if depo.taban != nil, let inc {
                Divider()
                if inc.hafif == true {
                    Button { eylem("tam") } label: { Label("Tam incele", systemImage: "arrow.down.circle") }
                }
                Button { eylem("yeniden") } label: { Label("Yeniden incele", systemImage: "arrow.clockwise") }
                Button { eylem("gizle") } label: { Label("Gizle", systemImage: "eye.slash") }
                Button(role: .destructive) { silSor = true } label: { Label("Sil", systemImage: "trash") }
            }
        } label: {
            Image(systemName: "ellipsis")
        }
        .accessibilityLabel("Eylemler")
    }

    private func eylem(_ e: String) {
        Task {
            guard await depo.incelemeEylem(id, e) else { return }
            tamam += 1
            if e == "sil" || e == "gizle" { kapat() }
        }
    }

    private func icerik(_ inc: Inc) -> some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                medya(inc)
                VStack(alignment: .leading, spacing: 6) {
                    Text(inc.baslikMetni).font(F.baslik).foregroundStyle(T.murekkep)
                        .fixedSize(horizontal: false, vertical: true)
                        .accessibilityAddTraits(.isHeader)
                    Text([inc.ad, inc.rozet ?? inc.tur, inc.gun].compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: " · "))
                        .font(F.alt).foregroundStyle(T.gumus)
                }
                .padding(.horizontal, 20).padding(.top, 18)

                VStack(alignment: .leading, spacing: 22) {
                    if let b = inc.bolum {
                        if [b.konu, b.dogru, b.yarar, b.bicim].contains(where: { $0?.isEmpty == false }) {
                            bolum("square.and.pencil", "Senin notun", b.istek)
                            bolum("text.alignleft", "Ne anlatıyor", b.konu)
                            bolum("checkmark.seal", "Doğru mu", b.dogru, bekliyor: inc.dogrulaniyor == true)
                            bolum("rectangle.on.rectangle", "Biçim", b.bicim)
                            if let f = b.yarar, !f.isEmpty { fikir(inc, "İşimize yarar mı", f) }
                        } else {
                            bolum("square.and.pencil", "Senin notun", b.istek)
                            bolum("bolt", "Kanca", b.kanca)
                            bolum("eyedropper", "Görsel dil", b.gorsel)
                            bolum("text.quote", "Anlatım", b.anlatim)
                            bolum("chart.line.uptrend.xyaxis", "Neden tutmuş", b.neden)
                            if let f = b.fikir, !f.isEmpty { fikir(inc, "Somut fikir", f) }
                        }
                    }
                    sorular(inc)
                }
                .padding(.horizontal, 20).padding(.top, 24).padding(.bottom, 32)
            }
        }
    }

    // İki kare yan yana: telefonda saklanan yalnız ilk ve son kare. İkincisi kenardan görünür, kaydırınca hizalanır.
    private func medya(_ inc: Inc) -> some View {
        let kareler: [Int] = inc.telefonKareleri
        let tek = kareler.count < 2
        return ScrollView(.horizontal, showsIndicators: false) {
            HStack(alignment: .top, spacing: 8) {
                ForEach(Array(kareler.enumerated()), id: \.element) { i, n in
                    kareKutusu(inc, n, i == 0 ? L("İlk") : L("Son"), tek)
                }
            }
            .scrollTargetLayout()
        }
        .contentMargins(.horizontal, 16, for: .scrollContent)
        .scrollTargetBehavior(.viewAligned)
        .scrollDisabled(tek)
    }

    private func kareKutusu(_ inc: Inc, _ n: Int, _ ad: String, _ tek: Bool) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Kare(id: inc.id, n: n)
                .frame(height: 400)
                .clipShape(RoundedRectangle(cornerRadius: 18, style: .continuous))
            if !tek {
                Text(ad)
                    .font(F.kod)
                    .foregroundStyle(T.gumus)
                    .padding(.leading, 2)
            }
        }
        .containerRelativeFrame(.horizontal) { w, _ in tek ? w : w * 0.7 }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(tek ? "Kare" : "\(ad) kare")
    }

    @ViewBuilder private func bolum(_ simge: String, _ ad: String, _ metin: String?, bekliyor: Bool = false) -> some View {
        if let metin, !metin.isEmpty {
            VStack(alignment: .leading, spacing: 6) {
                HStack(spacing: 6) {
                    Label(L(ad), systemImage: simge)
                    if bekliyor {
                        if !az { ProgressView().controlSize(.mini) }
                        Text("doğrulanıyor")
                    }
                }
                .font(F.altKalin).foregroundStyle(T.gumus)
                Text(Zaman.metin(metin, depo.bul(id)?.url)).font(F.govde).foregroundStyle(T.murekkep)
                    .tint(T.murekkep)
                    .fixedSize(horizontal: false, vertical: true)
            }
            .accessibilityElement(children: .combine)
        }
    }

    // Somut fikir: tek yüzey, içinde İşe dönüştür.
    private func fikir(_ inc: Inc, _ ad: String, _ metin: String) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            Label(L(ad), systemImage: "lightbulb").font(F.altKalin).foregroundStyle(T.gumus)
            Text(metin).font(F.govdeKalin).foregroundStyle(T.murekkep)
                .fixedSize(horizontal: false, vertical: true)
            Button { projeSor = true } label: {
                Label(isDurum == 2 ? L("Eklendi") : isDurum == 3 ? L("Gitmedi") : L("İşe dönüştür"),
                      systemImage: isDurum == 2 ? "checkmark.circle.fill" : isDurum == 3 ? "exclamationmark.circle" : "arrow.right.circle")
                    .frame(maxWidth: .infinity)
                    .contentTransition(.symbolEffect(.replace))
            }
            .buttonStyle(.bordered).controlSize(.large).tint(T.murekkep)
            .symbolEffect(.bounce, value: az ? 0 : isDurum)
            .disabled(depo.taban == nil || isDurum == 1)
            .padding(.top, 4)
            .confirmationDialog("Proje", isPresented: $projeSor, titleVisibility: .visible) {
                ForEach(depo.projeler, id: \.self) { p in
                    Button(p) { isGonder(inc, metin, p) }
                }
            }
        }
        .padding(16)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(T.yuzey, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
    }

    private func isGonder(_ inc: Inc, _ metin: String, _ proje: String) {
        guard let t = depo.taban else { return }
        isDurum = 1
        Task {
            let ok = await Gonderici.postJson("is", t, ["proje": proje, "metin": metin, "inceleme": inc.id])
            withAnimation(az ? nil : .smooth(duration: 0.3)) { isDurum = ok ? 2 : 3 }
            if ok { await depo.yenileIsler() }
            try? await Task.sleep(nanoseconds: 2_500_000_000)
            withAnimation(az ? nil : .smooth(duration: 0.3)) { isDurum = 0 }
        }
    }

    // Soru sor (v10 /soru): her soru tek küçük API çağrısı; son maliyet başlıkta görünür.
    private func sorular(_ inc: Inc) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack {
                Label("Sor", systemImage: "bubble.left").font(F.altKalin)
                Spacer()
                if let n = soruNot { Text(n).font(F.kod) }
            }
            .foregroundStyle(T.gumus)
            ForEach(Array((inc.sorular ?? []).enumerated()), id: \.offset) { _, s in
                VStack(alignment: .leading, spacing: 4) {
                    Text(s.soru ?? "").font(F.altKalin).foregroundStyle(T.gumus)
                    Text(Zaman.metin(s.cevap ?? "", inc.url)).font(F.govde).foregroundStyle(T.murekkep)
                        .tint(T.murekkep)
                        .fixedSize(horizontal: false, vertical: true)
                }
                .accessibilityElement(children: .combine)
            }
            HStack(spacing: 8) {
                TextField("Soru · ücretli", text: $soru)
                    .submitLabel(.send)
                    .onSubmit { sor(inc) }
                    .padding(.horizontal, 14).padding(.vertical, 11)
                    .background(T.yuzey, in: RoundedRectangle(cornerRadius: 20, style: .continuous))
                Button { sor(inc) } label: {
                    Group {
                        if soruyor { ProgressView() } else { Image(systemName: "arrow.up.circle.fill").font(.title) }
                    }
                    .frame(width: 44, height: 44)
                }
                .foregroundStyle(T.murekkep)
                .disabled(depo.taban == nil || soruyor || soru.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                .accessibilityLabel("Sor")
            }
        }
    }

    private func sor(_ inc: Inc) {
        let q = soru.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !q.isEmpty, !soruyor, depo.taban != nil else { return }
        soruyor = true
        soruNot = nil
        Task {
            switch await depo.sor(inc.id, q) {
            case .success(let s):
                soru = ""
                soruNot = String(format: "$%.4f", s.1)
            case .failure(let h):
                soruNot = h.metin
            }
            soruyor = false
        }
    }
}
