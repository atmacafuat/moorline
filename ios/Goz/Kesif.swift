import SwiftUI

// Kaydırmalı keşif: tam ekran kareler. Sağ = işe yarar (/geri yarar), sol = geç (yalnız bu telefonda), yukarı = işe ekle (/is).
// Kart parmağı izler, bırakınca yayla döner ya da uçar; dönüş sırasında yeniden tutulabilir. Düğmeler her zaman var
// (Reduce Motion'da uçuş yok, kart yerinde söner).
struct KesifEkrani: View {
    @EnvironmentObject private var depo: Depo
    @Environment(\.dismiss) private var kapat
    @Environment(\.accessibilityReduceMotion) private var az
    @AppStorage("kesifGecilen") private var gecilen = ""
    @State private var deste: [Inc] = []
    @State private var giden: Set<String> = []
    @State private var ucan: Set<String> = []
    @State private var kaymalar: [String: CGSize] = [:]
    @State private var isSor: Inc?
    @State private var secilen: String?   // "İşe ekle" penceresinde proje seçilen kart
    @State private var vurus = 0

    private enum Yon { case yarar, gec, isEkle }

    private var kalan: [Inc] { deste.filter { !giden.contains($0.id) } }
    private var ust: Inc? { kalan.first { !ucan.contains($0.id) } }

    var body: some View {
        ZStack {
            T.zemin.ignoresSafeArea()
            if ust == nil && ucan.isEmpty {
                Bos(simge: "rectangle.stack", ad: deste.isEmpty ? "Boş" : "Bitti")
            }
            ForEach(Array(kalan.prefix(3).reversed())) { i in kart(i) }
        }
        .safeAreaInset(edge: .top) { ustSerit }
        .safeAreaInset(edge: .bottom) { dugmeler }
        .sensoryFeedback(.impact(weight: .light), trigger: vurus)
        .onAppear {
            let g = Koleksiyon.kume(gecilen)
            deste = depo.incelemeler.filter { ($0.geri ?? "").isEmpty && !g.contains($0.id) }
        }
        .confirmationDialog("Proje", isPresented: Binding(get: { isSor != nil }, set: { if !$0 { isSor = nil } }),
                            titleVisibility: .visible, presenting: isSor) { inc in
            ForEach(depo.projeler, id: \.self) { p in
                Button(p) {
                    secilen = inc.id
                    let metin = [inc.bolum?.yarar, inc.bolum?.fikir, inc.baslikMetni].compactMap { $0 }.first { !$0.isEmpty } ?? inc.baslikMetni
                    Task {
                        if let t = depo.taban,
                           await Gonderici.postJson("is", t, ["proje": p, "metin": metin, "inceleme": inc.id]) {
                            // Kart yalnız iş gerçekten eklenince kalıcı geçilir (iptal/hata desteye döner).
                            giden.insert(inc.id)
                            gecilen = Koleksiyon.kume(gecilen).union([inc.id]).sorted().suffix(300).joined(separator: ",")
                            await depo.yenileIsler()
                        } else {
                            geriKoy(inc.id)
                        }
                    }
                }
            }
            Button("Vazgeç", role: .cancel) { geriKoy(inc.id) }
        }
        // Pencere proje seçilmeden kapandıysa kart geri gelir. Sıra ne olursa olsun doğru: başarıda yukarıda yeniden çıkar.
        .onChange(of: isSor?.id) { eski, yeni in
            if let eski, yeni == nil, secilen != eski { geriKoy(eski) }
            if yeni == nil { secilen = nil }
        }
    }

    private var ustSerit: some View {
        HStack {
            Button { kapat() } label: {
                Image(systemName: "xmark").font(.system(size: 15, weight: .semibold)).frame(width: 44, height: 44)
            }
            .buttonStyle(.glass)
            .accessibilityLabel("Kapat")
            Spacer()
            if !deste.isEmpty {
                Text("\(min(giden.count + ucan.count + 1, deste.count))/\(deste.count)")
                    .font(F.sayiAlt.weight(.medium)).foregroundStyle(T.gumus)
            }
        }
        .foregroundStyle(T.murekkep)
        .padding(.horizontal, 16)
    }

    private var dugmeler: some View {
        HStack(spacing: 14) {
            dugme("xmark", "Geç", .gec, T.murekkep)
            dugme("arrow.up", "İşe ekle", .isEkle, T.vurguYazi)
            dugme("checkmark.seal", "İşe yarar", .yarar, T.yesilYazi)
        }
        .padding(.horizontal, 24).padding(.bottom, 8)
        .disabled(ust == nil)
    }

    // Cam düğme; simge rengi kararın anlamı (yeşil yarar, mavi işe ekle).
    private func dugme(_ simge: String, _ ad: String, _ y: Yon, _ renk: Color) -> some View {
        Button { if let u = ust { karar(u, y) } } label: {
            Image(systemName: simge).font(.system(size: 20, weight: .semibold))
                .foregroundStyle(renk)
                .frame(maxWidth: .infinity, minHeight: 52)
        }
        .buttonStyle(.glass)
        .disabled(y != .gec && depo.taban == nil)
        .accessibilityLabel(L(ad))
    }

    private func kart(_ i: Inc) -> some View {
        let ustte = i.id == ust?.id
        let k = kaymalar[i.id] ?? .zero
        return KesifKart(inc: i, kayma: ustte ? k : .zero)
            .padding(.horizontal, 14).padding(.vertical, 6)
            .scaleEffect(ustte || ucan.contains(i.id) ? 1 : 0.95)
            .offset(k)
            .rotationEffect(.degrees(az ? 0 : Double(k.width / 24)), anchor: .bottom)
            .opacity(az && ucan.contains(i.id) ? 0 : 1)
            .allowsHitTesting(ustte)
            .gesture(
                DragGesture(minimumDistance: 8)
                    .onChanged { d in
                        // Hareket azaltılmışsa kart yerinde kalır; karar düğmelerle ya da kısa kaydırmayla.
                        if !az { kaymalar[i.id] = d.translation }
                    }
                    .onEnded { d in
                        let t = d.translation, v = d.predictedEndTranslation
                        let pc = depo.taban != nil
                        if pc && (t.width > 110 || v.width > 320) { karar(i, .yarar) }
                        else if t.width < -110 || v.width < -320 { karar(i, .gec) }
                        else if pc && (t.height < -130 || v.height < -380) { karar(i, .isEkle) }
                        else { withAnimation(H.yay) { kaymalar[i.id] = .zero } }
                    }
            )
            .accessibilityElement(children: .combine)
            .accessibilityAction(named: "İşe yarar") { karar(i, .yarar) }
            .accessibilityAction(named: "Geç") { karar(i, .gec) }
            .accessibilityAction(named: "İşe ekle") { karar(i, .isEkle) }
    }

    private func geriKoy(_ id: String) {
        withAnimation(H.yay) { _ = giden.remove(id) }
    }

    private func karar(_ i: Inc, _ y: Yon) {
        guard !ucan.contains(i.id), !giden.contains(i.id) else { return }
        vurus += 1
        switch y {
        case .yarar: Task { await depo.geriVer(i.id, "yarar") }
        case .gec: break
        case .isEkle: isSor = i
        }
        if y == .gec { gecilen = Koleksiyon.kume(gecilen).union([i.id]).sorted().suffix(300).joined(separator: ",") }
        let k = kaymalar[i.id] ?? .zero
        let hedef: CGSize = switch y {
        case .yarar: CGSize(width: 700, height: k.height + 40)
        case .gec: CGSize(width: -700, height: k.height + 40)
        case .isEkle: CGSize(width: k.width, height: -1100)
        }
        ucan.insert(i.id)
        withAnimation(az ? .easeOut(duration: 0.2) : H.cik.speed(0.7)) {
            if !az { kaymalar[i.id] = hedef }
        }
        Task {
            try? await Task.sleep(nanoseconds: 320_000_000)
            withAnimation(H.yay) {
                giden.insert(i.id)
                ucan.remove(i.id)
                kaymalar[i.id] = nil
            }
        }
    }
}

private struct KesifKart: View {
    let inc: Inc
    let kayma: CGSize

    var body: some View {
        let sekil = RoundedRectangle(cornerRadius: 22, style: .continuous)
        Color.black
            .overlay { Kare(id: inc.id, n: 1) }
            .overlay(alignment: .bottom) {
                VStack(alignment: .leading, spacing: 8) {
                    Text([inc.ad, inc.tur].compactMap { $0 }.joined(separator: " · "))
                        .font(F.dip.weight(.medium)).opacity(0.8)
                    Text(inc.baslikMetni).font(F.baslik).lineLimit(3).minimumScaleFactor(0.8)
                    if let s = inc.altSatir {
                        Text(s).font(F.govde).opacity(0.9).lineLimit(5)
                    }
                }
                .foregroundStyle(T.kartYazi)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(20)
                .padding(.top, 60)
                .background(LinearGradient(colors: [.clear, .black.opacity(0.85)], startPoint: .top, endPoint: .bottom))
            }
            .overlay(alignment: .top) { isaret }
            .clipShape(sekil)
            .overlay(sekil.stroke(T.cizgi, lineWidth: 1))
    }

    // Sürüklerken yön işareti: sağ yarar, sol geç, yukarı işe ekle.
    private var yon: (simge: String, guc: CGFloat) {
        let x = kayma.width, y = -kayma.height
        if y > abs(x) { return ("arrow.up.circle.fill", min(y / 130, 1)) }
        return x > 0 ? ("checkmark.seal.fill", min(x / 110, 1)) : ("xmark.circle.fill", min(-x / 110, 1))
    }

    private var isaret: some View {
        let y = yon
        return Image(systemName: y.simge)
            .font(.system(size: 54, weight: .semibold))
            .foregroundStyle(T.kartYazi)
            .opacity(Double(max(y.guc, 0)))
            .scaleEffect(0.8 + 0.2 * max(y.guc, 0))
            .padding(.top, 40)
            .accessibilityHidden(true)
    }
}
