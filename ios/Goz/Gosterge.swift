import SwiftUI
import Charts

// MARK: PC canlı göstergesi (GET /kumanda/sistem)

// Sorgu yalnız görünürken: kart 2 sn, panel 1 sn; arka planda ya da kapalıyken iş yok. Son 300 örnek (5 dk) bellekte.

struct Sistem: Decodable, Equatable {
    var cpuYuzde: Double?
    var ramKullanilanMb: Double?
    var ramToplamMb: Double?
    var ramYuzde: Double?
    var agGelenBaytSn: Double?
    var agGidenBaytSn: Double?
    var diskYuzde: Double?
    var diskBosGb: Double?
    var diskToplamGb: Double?
    var gpuYuzde: Double?
    var gpuIsiC: Double?
    var gpuVramKullanilanMb: Double?
    var gpuVramToplamMb: Double?
}

struct SistemOrnek: Identifiable {
    let id: Date
    let s: Sistem
}

@MainActor
final class Gosterge: ObservableObject {
    @Published private(set) var son: Sistem?
    @Published private(set) var gecmis: [SistemOrnek] = []
    private var sonSorgu = Date.distantPast
    static let sinir = 300

    func yenile(_ taban: URL) async {
        guard Date().timeIntervalSince(sonSorgu) > 0.8 else { return }
        sonSorgu = Date()
        var yeni: Sistem?
        if Demo.acik {
            yeni = Self.demo()
        } else if let (d, h) = await Kumanda.imzaliIstek(yontem: "GET", yol: "/kumanda/sistem", taban: taban), h.statusCode == 200 {
            let c = JSONDecoder()
            c.keyDecodingStrategy = .convertFromSnakeCase
            yeni = try? c.decode(Sistem.self, from: d)
        }
        guard let yeni else {
            son = nil // PC yanıt vermedi: eski değer canlı gibi kalmasın, halkalar "–" gösterir
            return
        }
        son = yeni
        gecmis.append(SistemOrnek(id: Date(), s: yeni))
        if gecmis.count > Self.sinir { gecmis.removeFirst(gecmis.count - Self.sinir) }
    }

    func dongu(_ taban: URL, aralik: Double) async {
        while !Task.isCancelled {
            await yenile(taban)
            try? await Task.sleep(for: .seconds(aralik))
        }
    }

    private static func demo() -> Sistem {
        Sistem(cpuYuzde: Double.random(in: 8...35), ramKullanilanMb: 14_200, ramToplamMb: 32_768, ramYuzde: 43,
               agGelenBaytSn: Double.random(in: 20_000...900_000), agGidenBaytSn: Double.random(in: 5_000...80_000),
               diskYuzde: 61, diskBosGb: 372, diskToplamGb: 953,
               gpuYuzde: Double.random(in: 2...20), gpuIsiC: 48, gpuVramKullanilanMb: 2_100, gpuVramToplamMb: 12_288)
    }
}

// MARK: Biçim

enum Bicim {
    static func yuzde(_ x: Double?) -> String { x.map { "\(Int($0.rounded()))" } ?? "–" }
    static func hiz(_ x: Double?) -> String {
        guard let x else { return "–" }
        return Int64(x).formatted(.byteCount(style: .binary)) + "/s"
    }
    static func isi(_ x: Double?) -> String { x.map { "\(Int($0.rounded()))°" } ?? "–" }
}

// MARK: Halka

struct YukHalkasi: View {
    let ad: String
    let deger: Double?
    var boy: CGFloat = 64
    var kalinlik: CGFloat = 6

    private var oran: CGFloat { CGFloat(min(max((deger ?? 0) / 100, 0), 1)) }

    var body: some View {
        ZStack {
            Circle().stroke(T.cizgi, lineWidth: kalinlik)
            Circle()
                .trim(from: 0, to: oran)
                .stroke(T.murekkep, style: StrokeStyle(lineWidth: kalinlik, lineCap: .round))
                .rotationEffect(.degrees(-90))
                .animation(.easeOut(duration: 0.4), value: oran)
            VStack(spacing: 0) {
                Text(Bicim.yuzde(deger)).font(F.mono(boy * 0.28)).monospacedDigit()
                Text(ad).font(F.dip).foregroundStyle(T.gumus)
            }
        }
        .frame(width: boy, height: boy)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(ad)
        .accessibilityValue(Bicim.yuzde(deger) + "%")
    }
}

struct KucukSatir: View {
    let s: Sistem?
    var body: some View {
        HStack(spacing: 14) {
            deger("arrow.down", Bicim.hiz(s?.agGelenBaytSn))
            deger("arrow.up", Bicim.hiz(s?.agGidenBaytSn))
            if s?.gpuIsiC != nil { deger("thermometer.medium", Bicim.isi(s?.gpuIsiC)) }
            deger("internaldrive", Bicim.yuzde(s?.diskYuzde) + "%")
        }
        .font(F.sayiAlt)
        .foregroundStyle(T.gumus)
        .lineLimit(1)
        .minimumScaleFactor(0.7)
    }

    private func deger(_ simge: String, _ metin: String) -> some View {
        HStack(spacing: 4) {
            Image(systemName: simge)
            Text(metin).monospacedDigit()
        }
    }
}

// MARK: Kart (PC sekmesi)

struct GostergeKarti: View {
    let taban: URL
    @StateObject private var g = Gosterge()
    @State private var panel = false
    @Environment(\.scenePhase) private var faz

    private var calis: Bool { faz == .active && !panel }

    var body: some View {
        Button { panel = true } label: { icerik }
            .buttonStyle(.plain)
            .task(id: "\(calis)\(taban)") { // adres değişince döngü yeni adresle yeniden başlar
                guard calis else { return }
                await g.dongu(taban, aralik: 2)
            }
            .fullScreenCover(isPresented: $panel) { GostergePaneli(taban: taban, g: g) }
    }

    private var icerik: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 0) {
                YukHalkasi(ad: "CPU", deger: g.son?.cpuYuzde)
                Spacer(minLength: 8)
                if g.son?.gpuYuzde != nil {
                    YukHalkasi(ad: "GPU", deger: g.son?.gpuYuzde)
                    Spacer(minLength: 8)
                }
                YukHalkasi(ad: "RAM", deger: g.son?.ramYuzde)
                Spacer(minLength: 8)
                Image(systemName: "arrow.up.left.and.arrow.down.right")
                    .foregroundStyle(T.ikincil)
                    .frame(width: 44, height: 44)
            }
            KucukSatir(s: g.son)
        }
        .padding(16)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(T.yuzey, in: RoundedRectangle(cornerRadius: 20, style: .continuous))
        .contentShape(RoundedRectangle(cornerRadius: 20, style: .continuous))
    }
}

// MARK: Tam ekran panel (dikey: halkalar + 5 dk grafiği; yatay: büyük rakamlı masa modu)

struct GrafikNoktasi: Identifiable {
    let id: String
    let t: Date
    let seri: String
    let y: Double
}

struct GostergePaneli: View {
    let taban: URL
    @ObservedObject var g: Gosterge
    @Environment(\.dismiss) private var kapat
    @Environment(\.scenePhase) private var faz
    @Environment(\.verticalSizeClass) private var dikeyBoy

    var body: some View {
        ZStack(alignment: .topTrailing) {
            T.zemin.ignoresSafeArea()
            if dikeyBoy == .compact { masa } else { dikey }
            kapatDugmesi
        }
        .statusBarHidden(dikeyBoy == .compact)
        .persistentSystemOverlays(dikeyBoy == .compact ? .hidden : .automatic)
        .task(id: "\(faz == .active)\(taban)") {
            guard faz == .active else { return }
            await g.dongu(taban, aralik: 1)
        }
        .onAppear {   // uygulama dikey kilitli (Temsilci.yon); panel açıkken yatay masa modu serbest
            UIApplication.shared.isIdleTimerDisabled = true
            Temsilci.yonAyarla(.allButUpsideDown)
        }
        .onDisappear {
            UIApplication.shared.isIdleTimerDisabled = false
            Temsilci.yonAyarla(.portrait)
        }
        .onChange(of: faz) { _, f in UIApplication.shared.isIdleTimerDisabled = f == .active }
    }

    private var kapatDugmesi: some View {
        Button { kapat() } label: {
            Image(systemName: "xmark")
                .font(.system(size: 17, weight: .semibold))
                .foregroundStyle(T.murekkep)
                .frame(width: 44, height: 44)
                .background(T.yuzey2, in: Circle())
        }
        .accessibilityLabel(Text("Kapat"))
        .padding(16)
    }

    private var dikey: some View {
        VStack(alignment: .leading, spacing: 24) {
            HStack(spacing: 0) {
                YukHalkasi(ad: "CPU", deger: g.son?.cpuYuzde, boy: 96, kalinlik: 8)
                Spacer(minLength: 8)
                if g.son?.gpuYuzde != nil {
                    YukHalkasi(ad: "GPU", deger: g.son?.gpuYuzde, boy: 96, kalinlik: 8)
                    Spacer(minLength: 8)
                }
                YukHalkasi(ad: "RAM", deger: g.son?.ramYuzde, boy: 96, kalinlik: 8)
            }
            .padding(.top, 72)
            KucukSatir(s: g.son)
            Etiket(metin: "Son 5 dk")
            grafik.frame(maxHeight: 260)
            Spacer(minLength: 0)
        }
        .padding(.horizontal, 24)
    }

    private var noktalar: [GrafikNoktasi] {
        var l: [GrafikNoktasi] = []
        for o in g.gecmis {
            let k = o.id.timeIntervalSince1970
            if let v = o.s.cpuYuzde { l.append(GrafikNoktasi(id: "c\(k)", t: o.id, seri: "CPU", y: v)) }
            if let v = o.s.gpuYuzde { l.append(GrafikNoktasi(id: "g\(k)", t: o.id, seri: "GPU", y: v)) }
            if let v = o.s.ramYuzde { l.append(GrafikNoktasi(id: "r\(k)", t: o.id, seri: "RAM", y: v)) }
        }
        return l
    }

    private var grafik: some View {
        let simdi = Date()
        let alan: ClosedRange<Date> = simdi.addingTimeInterval(-300)...simdi
        return Chart(noktalar) { n in
            LineMark(x: .value("t", n.t), y: .value("%", n.y))
                .foregroundStyle(by: .value("seri", n.seri))
                .interpolationMethod(.monotone)
        }
        .chartForegroundStyleScale(["CPU": T.murekkep, "GPU": T.ikincil, "RAM": T.gumus])
        .chartYScale(domain: 0.0...100.0)
        .chartXScale(domain: alan)
        .chartXAxis(.hidden)
        .chartYAxis {
            AxisMarks(position: .trailing, values: [0, 50, 100]) { _ in
                AxisGridLine()
                AxisValueLabel()
            }
        }
    }

    private var masa: some View {
        VStack(spacing: 16) {
            HStack(alignment: .firstTextBaseline, spacing: 0) {
                buyuk("CPU", g.son?.cpuYuzde)
                if g.son?.gpuYuzde != nil { buyuk("GPU", g.son?.gpuYuzde) }
                buyuk("RAM", g.son?.ramYuzde)
            }
            KucukSatir(s: g.son)
        }
        .padding(.horizontal, 32)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private func buyuk(_ ad: String, _ deger: Double?) -> some View {
        VStack(spacing: 4) {
            Text(Bicim.yuzde(deger))
                .font(.system(size: 120, weight: .light, design: .rounded))
                .monospacedDigit()
                .foregroundStyle(T.murekkep)
                .lineLimit(1)
                .minimumScaleFactor(0.4)
                .contentTransition(.numericText())
                .animation(.default, value: deger)
            Text(ad).font(F.bolum).foregroundStyle(T.gumus)
        }
        .frame(maxWidth: .infinity)
    }
}
