// vcam-test.exe - grabs frames from the "TelKam" camera through Media Foundation, like any app would.
//   vcam-test <out-prefix> [seconds=3]                 real virtual camera (MFEnumDeviceSources)
//   vcam-test --inproc <dll> <out-prefix> [seconds=3]  load the media source in-process (no registration)
// Reads NV12 1920x1080 for <seconds>, prints the measured fps, writes the Y plane of the frame 0.5 s before
// the end to <out-prefix>_1.y and of the last frame to <out-prefix>_2.y (check them with analiz.py).
#include <windows.h>
#include <mfapi.h>
#include <mfidl.h>
#include <mfreadwrite.h>
#include <stdio.h>
#include <vector>
#include "shared.h"

#define CHECK(x) do { HRESULT hr_ = (x); if (FAILED(hr_)) { wprintf(L"HATA 0x%08X: %S\n", hr_, #x); return 1; } } while (0)

static bool Save(const wchar_t* prefix, int idx, const std::vector<BYTE>& y)
{
    wchar_t path[MAX_PATH]; swprintf_s(path, L"%s_%d.y", prefix, idx);
    FILE* f = nullptr;
    if (_wfopen_s(&f, path, L"wb") || !f) return false;
    fwrite(y.data(), 1, y.size(), f);
    fclose(f);
    wprintf(L"yazildi: %s\n", path);
    return true;
}

int wmain(int argc, wchar_t** argv)
{
    int a = 1;
    const wchar_t* dll = nullptr;
    if (argc > 2 && !_wcsicmp(argv[1], L"--inproc")) { dll = argv[2]; a = 3; }
    if (argc <= a) { wprintf(L"kullanim: vcam-test [--inproc dll] <cikti-oneki> [saniye]\n"); return 2; }
    const wchar_t* prefix = argv[a];
    double seconds = argc > a + 1 ? _wtof(argv[a + 1]) : 3.0;

    CHECK(CoInitializeEx(nullptr, COINIT_MULTITHREADED));
    CHECK(MFStartup(MF_VERSION));
    IMFMediaSource* source = nullptr;
    if (dll) {
        HMODULE m = LoadLibraryW(dll);
        if (!m) { wprintf(L"DLL yuklenemedi\n"); return 1; }
        auto get = (HRESULT(STDAPICALLTYPE*)(REFCLSID, REFIID, void**))GetProcAddress(m, "DllGetClassObject");
        CLSID clsid; CLSIDFromString(TELKAM_CLSID_STR, &clsid);
        IClassFactory* cf = nullptr; IMFActivate* act = nullptr;
        CHECK(get(clsid, IID_PPV_ARGS(&cf)));
        CHECK(cf->CreateInstance(nullptr, IID_PPV_ARGS(&act)));
        CHECK(act->ActivateObject(IID_PPV_ARGS(&source)));
    } else {
        IMFAttributes* attrs = nullptr; IMFActivate** devs = nullptr; UINT32 count = 0;
        CHECK(MFCreateAttributes(&attrs, 1));
        CHECK(attrs->SetGUID(MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID));
        CHECK(MFEnumDeviceSources(attrs, &devs, &count));
        for (UINT32 i = 0; i < count; i++) {
            wchar_t* name = nullptr; UINT32 len;
            devs[i]->GetAllocatedString(MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME, &name, &len);
            wprintf(L"kamera %u: %s\n", i, name ? name : L"?");
            if (name && !wcsncmp(name, TELKAM_CAMERA_NAME, wcslen(TELKAM_CAMERA_NAME)) && !source) CHECK(devs[i]->ActivateObject(IID_PPV_ARGS(&source)));
            CoTaskMemFree(name);
        }
        if (!source) { wprintf(L"Odak bulunamadi\n"); return 1; }
    }

    IMFSourceReader* reader = nullptr;
    CHECK(MFCreateSourceReaderFromMediaSource(source, nullptr, &reader));
    IMFMediaType* type = nullptr;
    for (DWORD i = 0; SUCCEEDED(reader->GetNativeMediaType(0, i, &type)); i++) {
        UINT32 w, h, n, d; MFGetAttributeSize(type, MF_MT_FRAME_SIZE, &w, &h); MFGetAttributeRatio(type, MF_MT_FRAME_RATE, &n, &d);
        GUID sub; type->GetGUID(MF_MT_SUBTYPE, &sub);
        wprintf(L"tip %u: %ux%u %.2f fps %s\n", i, w, h, (double)n / d, sub == MFVideoFormat_NV12 ? L"NV12" : L"?");
        type->Release();
    }
    CHECK(reader->GetNativeMediaType(0, 0, &type));
    CHECK(reader->SetCurrentMediaType(0, nullptr, type));
    UINT32 w, h; MFGetAttributeSize(type, MF_MT_FRAME_SIZE, &w, &h);

    std::vector<BYTE> y((size_t)w * h);
    std::vector<std::pair<LONGLONG, std::vector<BYTE>>> ring;
    LARGE_INTEGER f, t0, t; QueryPerformanceFrequency(&f); QueryPerformanceCounter(&t0);
    int frames = 0;
    LONGLONG firstFrameAt = 0;
    for (;;) {
        DWORD flags = 0; IMFSample* s = nullptr;
        CHECK(reader->ReadSample(MF_SOURCE_READER_FIRST_VIDEO_STREAM, 0, nullptr, &flags, nullptr, &s));
        QueryPerformanceCounter(&t);
        if (!s) continue;
        IMFMediaBuffer* b = nullptr; BYTE* p; DWORD len;
        CHECK(s->ConvertToContiguousBuffer(&b));
        CHECK(b->Lock(&p, nullptr, &len));
        if (len >= y.size()) memcpy(y.data(), p, y.size());
        b->Unlock(); b->Release(); s->Release();
        if (!frames++) firstFrameAt = t.QuadPart;
        ring.push_back({ t.QuadPart, y });
        if (ring.size() > 40) ring.erase(ring.begin());
        if (t.QuadPart - t0.QuadPart > f.QuadPart * seconds) break;
    }
    double span = (double)(t.QuadPart - firstFrameAt) / f.QuadPart;
    wprintf(L"%d kare, %.2f fps\n", frames, frames > 1 ? (frames - 1) / span : 0.0);
    size_t older = 0;
    for (size_t i = 0; i < ring.size(); i++) if (t.QuadPart - ring[i].first >= f.QuadPart / 2) older = i;
    bool ok = Save(prefix, 1, ring[older].second) && Save(prefix, 2, ring.back().second);
    wprintf(L"boyut %ux%u\n", w, h);
    reader->Release();
    source->Shutdown();
    source->Release();
    MFShutdown();
    return ok ? 0 : 1;
}
