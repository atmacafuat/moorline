// TelKamVCam.dll - media source behind the Windows 11 "TelKam" virtual camera (MFCreateVirtualCamera).
// Loaded by the Frame Server service (LocalService, session 0); reads NV12 frames from shared memory
// (contract in shared.h) and shows a "TELKAM / BAGLANTI YOK" card when there is no fresh frame.
//
// Compact rewrite modelled on VCamSample by Simon Mourier (https://github.com/smourier/VCamSample, MIT):
// same interface set the Frame Server expects (IMFActivate -> IMFMediaSourceEx + IMFGetService + IKsControl
// + IMFSampleAllocatorControl; IMFMediaStream2 + IKsControl; both expose IMFAttributes). CPU only, NV12 only.
#include <windows.h>
#include <sddl.h>
#include <wtsapi32.h>
#pragma comment(lib, "wtsapi32.lib")
#include <mfapi.h>
#include <mfidl.h>
#include <mferror.h>
#include <mfvirtualcamera.h>
#include <ks.h>
#include <ksmedia.h>
#include <ksproxy.h>
#include <wrl/client.h>
#include <mutex>
#include <vector>
#include <string.h>
#include "shared.h"

#pragma comment(linker, "/EXPORT:DllGetClassObject,PRIVATE")
#pragma comment(linker, "/EXPORT:DllCanUnloadNow,PRIVATE")
#pragma comment(linker, "/EXPORT:DllRegisterServer,PRIVATE")
#pragma comment(linker, "/EXPORT:DllUnregisterServer,PRIVATE")

using Microsoft::WRL::ComPtr;
static HMODULE g_module;
static const CLSID CLSID_TelKam = { 0xe496fa53, 0x5a62, 0x4f67, { 0xa1, 0x55, 0xf6, 0x68, 0x35, 0x6d, 0x0c, 0xd6 } };

#define RIF(x) do { HRESULT hr_ = (x); if (FAILED(hr_)) return hr_; } while (0)

// ---------- boilerplate forwarding ----------
#define COM_REF \
    LONG _ref = 1; \
    STDMETHODIMP_(ULONG) AddRef() override { return InterlockedIncrement(&_ref); } \
    STDMETHODIMP_(ULONG) Release() override { LONG r = InterlockedDecrement(&_ref); if (!r) delete this; return r; }

#define FWD_ATTRS(A) \
    STDMETHODIMP GetItem(REFGUID k, PROPVARIANT* v) override { return A->GetItem(k, v); } \
    STDMETHODIMP GetItemType(REFGUID k, MF_ATTRIBUTE_TYPE* t) override { return A->GetItemType(k, t); } \
    STDMETHODIMP CompareItem(REFGUID k, REFPROPVARIANT v, BOOL* r) override { return A->CompareItem(k, v, r); } \
    STDMETHODIMP Compare(IMFAttributes* o, MF_ATTRIBUTES_MATCH_TYPE m, BOOL* r) override { return A->Compare(o, m, r); } \
    STDMETHODIMP GetUINT32(REFGUID k, UINT32* v) override { return A->GetUINT32(k, v); } \
    STDMETHODIMP GetUINT64(REFGUID k, UINT64* v) override { return A->GetUINT64(k, v); } \
    STDMETHODIMP GetDouble(REFGUID k, double* v) override { return A->GetDouble(k, v); } \
    STDMETHODIMP GetGUID(REFGUID k, GUID* v) override { return A->GetGUID(k, v); } \
    STDMETHODIMP GetStringLength(REFGUID k, UINT32* l) override { return A->GetStringLength(k, l); } \
    STDMETHODIMP GetString(REFGUID k, LPWSTR s, UINT32 n, UINT32* l) override { return A->GetString(k, s, n, l); } \
    STDMETHODIMP GetAllocatedString(REFGUID k, LPWSTR* s, UINT32* l) override { return A->GetAllocatedString(k, s, l); } \
    STDMETHODIMP GetBlobSize(REFGUID k, UINT32* n) override { return A->GetBlobSize(k, n); } \
    STDMETHODIMP GetBlob(REFGUID k, UINT8* b, UINT32 n, UINT32* r) override { return A->GetBlob(k, b, n, r); } \
    STDMETHODIMP GetAllocatedBlob(REFGUID k, UINT8** b, UINT32* n) override { return A->GetAllocatedBlob(k, b, n); } \
    STDMETHODIMP GetUnknown(REFGUID k, REFIID i, LPVOID* p) override { return A->GetUnknown(k, i, p); } \
    STDMETHODIMP SetItem(REFGUID k, REFPROPVARIANT v) override { return A->SetItem(k, v); } \
    STDMETHODIMP DeleteItem(REFGUID k) override { return A->DeleteItem(k); } \
    STDMETHODIMP DeleteAllItems() override { return A->DeleteAllItems(); } \
    STDMETHODIMP SetUINT32(REFGUID k, UINT32 v) override { return A->SetUINT32(k, v); } \
    STDMETHODIMP SetUINT64(REFGUID k, UINT64 v) override { return A->SetUINT64(k, v); } \
    STDMETHODIMP SetDouble(REFGUID k, double v) override { return A->SetDouble(k, v); } \
    STDMETHODIMP SetGUID(REFGUID k, REFGUID v) override { return A->SetGUID(k, v); } \
    STDMETHODIMP SetString(REFGUID k, LPCWSTR v) override { return A->SetString(k, v); } \
    STDMETHODIMP SetBlob(REFGUID k, const UINT8* b, UINT32 n) override { return A->SetBlob(k, b, n); } \
    STDMETHODIMP SetUnknown(REFGUID k, IUnknown* u) override { return A->SetUnknown(k, u); } \
    STDMETHODIMP LockStore() override { return A->LockStore(); } \
    STDMETHODIMP UnlockStore() override { return A->UnlockStore(); } \
    STDMETHODIMP GetCount(UINT32* n) override { return A->GetCount(n); } \
    STDMETHODIMP GetItemByIndex(UINT32 i, GUID* k, PROPVARIANT* v) override { return A->GetItemByIndex(i, k, v); } \
    STDMETHODIMP CopyAllItems(IMFAttributes* d) override { return A->CopyAllItems(d); }

// event generator -> IMFMediaEventQueue (queue copied under lock, called outside it: GetEvent may block)
#define FWD_EVENTS \
    ComPtr<IMFMediaEventQueue> Q() { std::lock_guard<std::mutex> l(_m); return _queue; } \
    STDMETHODIMP BeginGetEvent(IMFAsyncCallback* c, IUnknown* s) override { auto q = Q(); return q ? q->BeginGetEvent(c, s) : MF_E_SHUTDOWN; } \
    STDMETHODIMP EndGetEvent(IMFAsyncResult* r, IMFMediaEvent** e) override { auto q = Q(); return q ? q->EndGetEvent(r, e) : MF_E_SHUTDOWN; } \
    STDMETHODIMP GetEvent(DWORD f, IMFMediaEvent** e) override { auto q = Q(); return q ? q->GetEvent(f, e) : MF_E_SHUTDOWN; } \
    STDMETHODIMP QueueEvent(MediaEventType t, REFGUID g, HRESULT h, const PROPVARIANT* v) override { auto q = Q(); return q ? q->QueueEventParamVar(t, g, h, v) : MF_E_SHUTDOWN; }

#define KS_STUB \
    STDMETHODIMP KsProperty(PKSPROPERTY, ULONG, LPVOID, ULONG, ULONG*) override { return HRESULT_FROM_WIN32(ERROR_SET_NOT_FOUND); } \
    STDMETHODIMP KsMethod(PKSMETHOD, ULONG, LPVOID, ULONG, ULONG*) override { return HRESULT_FROM_WIN32(ERROR_SET_NOT_FOUND); } \
    STDMETHODIMP KsEvent(PKSEVENT, ULONG, LPVOID, ULONG, ULONG*) override { return HRESULT_FROM_WIN32(ERROR_SET_NOT_FOUND); }

// ---------- "no signal" card: 5x7 font ----------
static const char* kGlyphs = "TELKAMBGNIYOD";
static const unsigned char kFont[][7] = {
    {31,4,4,4,4,4,4}, {31,16,16,30,16,16,31}, {16,16,16,16,16,16,31}, {17,18,20,24,20,18,17},
    {14,17,17,31,17,17,17}, {17,27,21,21,17,17,17}, {30,17,17,30,17,17,30}, {14,17,16,23,17,17,15},
    {17,25,21,19,17,17,17}, {14,4,4,4,4,4,14}, {17,17,10,4,4,4,4}, {14,17,17,17,17,17,14},
    {30,17,17,17,17,17,30},
};

static void DrawText(BYTE* y, UINT w, UINT h, const char* s, UINT scale, UINT cy)
{
    UINT len = (UINT)strlen(s), x0 = (w - len * 6 * scale) / 2;
    for (UINT i = 0; i < len; i++) {
        const char* g = strchr(kGlyphs, s[i]);
        if (!g || s[i] == ' ') continue;
        for (UINT r = 0; r < 7 * scale; r++)
            for (UINT c = 0; c < 5 * scale; c++)
                if (kFont[g - kGlyphs][r / scale] & (16 >> (c / scale))) {
                    UINT px = x0 + i * 6 * scale + c, py = cy + r;
                    if (px < w && py < h) y[py * w + px] = 235;
                }
    }
}

// card: Y=40 background, light frame, text. Packed NV12 (stride == w).
static std::vector<BYTE> MakeCard(UINT w, UINT h)
{
    std::vector<BYTE> f(w * h * 3 / 2, 128);
    memset(f.data(), 40, w * h);
    UINT m = h / 16, t = h / 135 + 1;
    for (UINT yy = m; yy < h - m; yy++)
        for (UINT xx = m; xx < w - m; xx++)
            if (yy < m + t || yy >= h - m - t || xx < m + t || xx >= w - m - t) f[yy * w + xx] = 180;
    DrawText(f.data(), w, h, "ODAK", h / 60, h / 2 - h / 60 * 9);
    DrawText(f.data(), w, h, "BAGLANTI YOK", h / 120, h / 2 + h / 60 * 2);
    return f;
}

// nearest-neighbour NV12 copy/scale, src packed (stride sw), dst pitch dp
static void CopyNV12(const BYTE* src, UINT sw, UINT sh, BYTE* dst, LONG dp, UINT dw, UINT dh)
{
    const BYTE* suv = src + (size_t)sw * sh;
    BYTE* duv = dst + (size_t)dp * dh;
    if (sw == dw && sh == dh) {
        for (UINT r = 0; r < dh; r++) memcpy(dst + (size_t)r * dp, src + (size_t)r * sw, dw);
        for (UINT r = 0; r < dh / 2; r++) memcpy(duv + (size_t)r * dp, suv + (size_t)r * sw, dw);
        return;
    }
    for (UINT r = 0; r < dh; r++) {
        const BYTE* s = src + (size_t)(r * sh / dh) * sw;
        BYTE* d = dst + (size_t)r * dp;
        for (UINT c = 0; c < dw; c++) d[c] = s[c * sw / dw];
    }
    for (UINT r = 0; r < dh / 2; r++) {
        const BYTE* s = suv + (size_t)(r * sh / dh) * sw;
        BYTE* d = duv + (size_t)r * dp;
        for (UINT c = 0; c < dw / 2; c++) { UINT sc = (c * sw / dw) * 2; d[2 * c] = s[sc]; d[2 * c + 1] = s[sc + 1]; }
    }
}

static const wchar_t* MapName()
{
    // TELKAM_MAP env override exists only for in-process tests (vcam-test --inproc); the service never has it.
    static wchar_t name[128];
    if (!GetEnvironmentVariableW(L"TELKAM_MAP", name, 128)) wcscpy_s(name, TELKAM_MAP_NAME);
    return name;
}

// ---------- stream ----------
struct Stream : IMFMediaStream2, IMFAttributes, IKsControl
{
    COM_REF
    std::mutex _m;
    ComPtr<IMFAttributes> _attrs;
    ComPtr<IMFMediaEventQueue> _queue;
    ComPtr<IMFStreamDescriptor> _desc;
    ComPtr<IMFMediaSource> _source;
    ComPtr<IMFVideoSampleAllocatorEx> _alloc;
    MF_STREAM_STATE _state = MF_STREAM_STATE_STOPPED;
    UINT32 _w = 1920, _h = 1080, _fn = 30, _fd = 1;
    std::vector<BYTE> _card;
    HANDLE _map = nullptr, _timer = nullptr;
    TelKamHeader* _hdr = nullptr;
    DWORD _lastTry = 0;
    LONGLONG _due = 0, _qpf = 0;

    ~Stream() { Close(); if (_timer) CloseHandle(_timer); }

    HRESULT Init(IMFMediaSource* src)
    {
        _source = src;
        LARGE_INTEGER f; QueryPerformanceFrequency(&f); _qpf = f.QuadPart;
        _timer = CreateWaitableTimerExW(nullptr, nullptr, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS);
        RIF(MFCreateAttributes(&_attrs, 4));
        RIF(_attrs->SetGUID(MF_DEVICESTREAM_STREAM_CATEGORY, PINNAME_VIDEO_CAPTURE));
        RIF(_attrs->SetUINT32(MF_DEVICESTREAM_STREAM_ID, 0));
        RIF(_attrs->SetUINT32(MF_DEVICESTREAM_FRAMESERVER_SHARED, 1));
        RIF(_attrs->SetUINT32(MF_DEVICESTREAM_ATTRIBUTE_FRAMESOURCE_TYPES, MFFrameSourceTypes_Color));
        RIF(MFCreateEventQueue(&_queue));

        const UINT32 modes[][3] = { {1920, 1080, 30}, {1920, 1080, 60}, {1280, 720, 30}, {1280, 720, 60}, {3840, 2160, 30}, {3840, 2160, 60} };
        constexpr int N = _countof(modes);
        IMFMediaType* types[N] = {};
        for (int i = 0; i < N; i++) {
            ComPtr<IMFMediaType> t;
            RIF(MFCreateMediaType(&t));
            t->SetGUID(MF_MT_MAJOR_TYPE, MFMediaType_Video);
            t->SetGUID(MF_MT_SUBTYPE, MFVideoFormat_NV12);
            t->SetUINT32(MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive);
            t->SetUINT32(MF_MT_ALL_SAMPLES_INDEPENDENT, TRUE);
            MFSetAttributeSize(t.Get(), MF_MT_FRAME_SIZE, modes[i][0], modes[i][1]);
            MFSetAttributeRatio(t.Get(), MF_MT_FRAME_RATE, modes[i][2], 1);
            MFSetAttributeRatio(t.Get(), MF_MT_PIXEL_ASPECT_RATIO, 1, 1);
            t->SetUINT32(MF_MT_DEFAULT_STRIDE, modes[i][0]);
            t->SetUINT32(MF_MT_AVG_BITRATE, modes[i][0] * modes[i][1] * 12 * modes[i][2]);
            types[i] = t.Detach();
        }
        HRESULT hr = MFCreateStreamDescriptor(0, N, types, &_desc);
        ComPtr<IMFMediaTypeHandler> handler;
        if (SUCCEEDED(hr)) hr = _desc->GetMediaTypeHandler(&handler);
        if (SUCCEEDED(hr)) hr = handler->SetCurrentMediaType(types[0]);
        for (auto t : types) t->Release();
        return hr;
    }

    HRESULT Start(IMFMediaType* type)
    {
        std::lock_guard<std::mutex> l(_m);
        if (!_queue) return MF_E_SHUTDOWN;
        ComPtr<IMFMediaType> cur = type;
        if (!cur) { ComPtr<IMFMediaTypeHandler> h; RIF(_desc->GetMediaTypeHandler(&h)); RIF(h->GetCurrentMediaType(&cur)); }
        RIF(MFGetAttributeSize(cur.Get(), MF_MT_FRAME_SIZE, &_w, &_h));
        if (FAILED(MFGetAttributeRatio(cur.Get(), MF_MT_FRAME_RATE, &_fn, &_fd)) || !_fn || !_fd) { _fn = 30; _fd = 1; }
        if (!_alloc) RIF(MFCreateVideoSampleAllocatorEx(IID_PPV_ARGS(&_alloc)));
        _alloc->UninitializeSampleAllocator();
        RIF(_alloc->InitializeSampleAllocator(10, cur.Get()));
        _card = MakeCard(_w, _h);
        _due = 0;
        _state = MF_STREAM_STATE_RUNNING;
        return _queue->QueueEventParamVar(MEStreamStarted, GUID_NULL, S_OK, nullptr);
    }

    HRESULT Stop()
    {
        std::lock_guard<std::mutex> l(_m);
        if (!_queue) return MF_E_SHUTDOWN;
        if (_alloc) _alloc->UninitializeSampleAllocator();
        _state = MF_STREAM_STATE_STOPPED;
        return _queue->QueueEventParamVar(MEStreamStopped, GUID_NULL, S_OK, nullptr);
    }

    void Shutdown()
    {
        std::lock_guard<std::mutex> l(_m);
        if (_queue) _queue->Shutdown();
        _queue.Reset();
        if (_alloc) _alloc->UninitializeSampleAllocator();
        _alloc.Reset();
        _source.Reset();
        Close();
    }

    void Close()
    {
        if (_hdr) UnmapViewOfFile(_hdr);
        if (_map) CloseHandle(_map);
        _hdr = nullptr; _map = nullptr;
    }

    // SID string of the user who may map the frame: our own token user, or, when we run as the
    // Frame Server (LocalService/SYSTEM), the user of the active console session.
    static wchar_t* UserSid()
    {
        wchar_t* out = nullptr;
        HANDLE tok = nullptr;
        if (OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &tok)) {
            BYTE buf[128]; DWORD n = 0;
            if (GetTokenInformation(tok, TokenUser, buf, sizeof(buf), &n)) {
                PSID sid = ((TOKEN_USER*)buf)->User.Sid;
                if (!IsWellKnownSid(sid, WinLocalServiceSid) && !IsWellKnownSid(sid, WinLocalSystemSid) && !IsWellKnownSid(sid, WinNetworkServiceSid))
                    ConvertSidToStringSidW(sid, &out);
            }
            CloseHandle(tok);
        }
        if (out) return out;
        DWORD sess = WTSGetActiveConsoleSessionId();
        LPWSTR user = nullptr, dom = nullptr; DWORD ul = 0, dl = 0;
        if (sess != 0xFFFFFFFF && WTSQuerySessionInformationW(WTS_CURRENT_SERVER_HANDLE, sess, WTSUserName, &user, &ul) && WTSQuerySessionInformationW(WTS_CURRENT_SERVER_HANDLE, sess, WTSDomainName, &dom, &dl) && user && *user) {
            wchar_t acct[512]; swprintf(acct, 512, L"%s\\%s", dom ? dom : L"", user);
            BYTE sb[SECURITY_MAX_SID_SIZE]; DWORD sn = sizeof(sb), dn = 256; wchar_t dname[256]; SID_NAME_USE use;
            if (LookupAccountNameW(nullptr, acct, (PSID)sb, &sn, dname, &dn, &use)) ConvertSidToStringSidW((PSID)sb, &out);
        }
        if (user) WTSFreeMemory(user);
        if (dom) WTSFreeMemory(dom);
        return out;
    }

    // Creates Global\TelKamFrame (works in the Frame Server: LocalService has SeCreateGlobalPrivilege),
    // or opens it if a user-session process loaded us. Retried at most once per second.
    TelKamHeader* Map()
    {
        if (_hdr) return _hdr;
        DWORD now = GetTickCount();
        if (_lastTry && now - _lastTry < 1000) return nullptr;
        _lastTry = now ? now : 1;
        PSECURITY_DESCRIPTOR sd = nullptr;
        // v1 hardening: SYSTEM, LocalService (Frame Server) and the one interactive user only; medium integrity label
        wchar_t sddl[256];
        wchar_t* usid = UserSid();
        if (!usid) return nullptr;   // fail closed: no user SID, no mapping
        swprintf(sddl, 256, L"D:P(A;;GA;;;SY)(A;;GA;;;LS)(A;;GA;;;%s)S:(ML;;NW;;;ME)", usid);
        LocalFree(usid);
        ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl, SDDL_REVISION_1, &sd, nullptr);
        SECURITY_ATTRIBUTES sa = { sizeof(sa), sd, FALSE };
        HANDLE h = CreateFileMappingW(INVALID_HANDLE_VALUE, &sa, PAGE_READWRITE, 0, TELKAM_MAP_SIZE, MapName());
        bool created = h && GetLastError() != ERROR_ALREADY_EXISTS;
        if (sd) LocalFree(sd);
        if (!h) h = OpenFileMappingW(FILE_MAP_READ | FILE_MAP_WRITE, FALSE, MapName());
        if (!h) return nullptr;
        auto hdr = (TelKamHeader*)MapViewOfFile(h, FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, TELKAM_MAP_SIZE);
        if (!hdr) { CloseHandle(h); return nullptr; }
        if (created) {
            hdr->version = TELKAM_VERSION;
            hdr->headerSize = TELKAM_HEADER_SIZE;
            hdr->slotSize = TELKAM_SLOT_SIZE;
            InterlockedExchange((volatile LONG*)&hdr->magic, (LONG)TELKAM_MAGIC);
        }
        _map = h; _hdr = hdr;
        return hdr;
    }

    // Writer memory is untrusted (we run in a service): snapshot and bound-check everything.
    bool CopyShared(BYTE* dst, LONG pitch)
    {
        TelKamHeader* hdr = Map();
        if (!hdr || hdr->magic != TELKAM_MAGIC) return false;
        InterlockedIncrement64(&hdr->readCount);
        for (int attempt = 0; attempt < 2; attempt++) {
            LONG64 s = InterlockedCompareExchange64(&hdr->seq, 0, 0);
            if (s <= 0) return false;
            TelKamSlot slot = hdr->slots[s & 1];
            LARGE_INTEGER now; QueryPerformanceCounter(&now);
            LONGLONG age = now.QuadPart - slot.qpc;
            if (age < -_qpf || age > _qpf * TELKAM_STALE_MS / 1000) return false;
            if (slot.format != TELKAM_FOURCC_NV12 || slot.width < 2 || slot.height < 2 || ((slot.width | slot.height) & 1) ||
                slot.width > 8192 || (UINT64)slot.width * slot.height * 3 / 2 > TELKAM_SLOT_SIZE) return false;
            const BYTE* src = (const BYTE*)hdr + TELKAM_HEADER_SIZE + (size_t)(s & 1) * TELKAM_SLOT_SIZE;
            CopyNV12(src, slot.width, slot.height, dst, pitch, _w, _h);
            if (InterlockedCompareExchange64(&hdr->seq, 0, 0) == s) break; // writer did not lap us (else retry once; 2nd torn copy is kept)
        }
        return true;
    }

    void Pace() // hold the negotiated frame rate: the pipeline pulls as fast as we answer
    {
        LONGLONG interval = _qpf * _fd / _fn;
        LARGE_INTEGER now; QueryPerformanceCounter(&now);
        if (!_due || now.QuadPart - _due > interval * 2) _due = now.QuadPart;
        LONGLONG wait = _due - now.QuadPart;
        if (wait > 0 && _timer) {
            LARGE_INTEGER rel; rel.QuadPart = -(wait * 10000000 / _qpf);
            if (SetWaitableTimer(_timer, &rel, 0, nullptr, nullptr, FALSE)) WaitForSingleObject(_timer, 1000);
        }
        _due += interval;
    }

    // IUnknown
    STDMETHODIMP QueryInterface(REFIID riid, void** ppv) override
    {
        if (!ppv) return E_POINTER;
        if (riid == __uuidof(IUnknown) || riid == __uuidof(IMFMediaEventGenerator) || riid == __uuidof(IMFMediaStream) || riid == __uuidof(IMFMediaStream2))
            *ppv = static_cast<IMFMediaStream2*>(this);
        else if (riid == __uuidof(IMFAttributes)) *ppv = static_cast<IMFAttributes*>(this);
        else if (riid == __uuidof(IKsControl)) *ppv = static_cast<IKsControl*>(this);
        else { *ppv = nullptr; return E_NOINTERFACE; }
        AddRef();
        return S_OK;
    }
    FWD_ATTRS(_attrs)
    FWD_EVENTS
    KS_STUB

    // IMFMediaStream
    STDMETHODIMP GetMediaSource(IMFMediaSource** pp) override
    {
        std::lock_guard<std::mutex> l(_m);
        if (!pp) return E_POINTER;
        if (!_source) return MF_E_SHUTDOWN;
        return _source.CopyTo(pp);
    }
    STDMETHODIMP GetStreamDescriptor(IMFStreamDescriptor** pp) override
    {
        std::lock_guard<std::mutex> l(_m);
        if (!pp) return E_POINTER;
        if (!_desc) return MF_E_SHUTDOWN;
        return _desc.CopyTo(pp);
    }
    STDMETHODIMP RequestSample(IUnknown* token) override
    {
        std::lock_guard<std::mutex> l(_m);
        if (!_queue || !_alloc) return MF_E_SHUTDOWN;
        if (_state != MF_STREAM_STATE_RUNNING) return MF_E_MEDIA_SOURCE_WRONGSTATE;
        Pace();
        ComPtr<IMFSample> sample;
        ComPtr<IMFMediaBuffer> buf;
        RIF(_alloc->AllocateSample(&sample));
        RIF(sample->GetBufferByIndex(0, &buf));
        ComPtr<IMF2DBuffer2> b2;
        BYTE* scan0 = nullptr; BYTE* start = nullptr; LONG pitch = 0; DWORD len = 0;
        if (SUCCEEDED(buf.As(&b2)) && SUCCEEDED(b2->Lock2DSize(MF2DBuffer_LockFlags_Write, &scan0, &pitch, &start, &len))) {
            if (pitch < (LONG)_w) { b2->Unlock2D(); return E_UNEXPECTED; }
            if (!CopyShared(scan0, pitch)) CopyNV12(_card.data(), _w, _h, scan0, pitch, _w, _h);
            b2->Unlock2D();
        } else {
            DWORD max = 0;
            RIF(buf->Lock(&start, &max, nullptr));
            if (max < _w * _h * 3 / 2) { buf->Unlock(); return E_UNEXPECTED; }
            if (!CopyShared(start, _w)) memcpy(start, _card.data(), _card.size());
            buf->Unlock();
            buf->SetCurrentLength(_w * _h * 3 / 2);
        }
        RIF(sample->SetSampleTime(MFGetSystemTime()));
        RIF(sample->SetSampleDuration(10000000LL * _fd / _fn));
        if (token) RIF(sample->SetUnknown(MFSampleExtension_Token, token));
        return _queue->QueueEventParamUnk(MEMediaSample, GUID_NULL, S_OK, sample.Get());
    }
    // IMFMediaStream2
    STDMETHODIMP SetStreamState(MF_STREAM_STATE v) override { std::lock_guard<std::mutex> l(_m); _state = v; return S_OK; }
    STDMETHODIMP GetStreamState(MF_STREAM_STATE* v) override { if (!v) return E_POINTER; *v = _state; return S_OK; }
};

// ---------- source ----------
struct Source : IMFMediaSourceEx, IMFAttributes, IMFGetService, IKsControl, IMFSampleAllocatorControl
{
    COM_REF
    std::mutex _m;
    ComPtr<IMFAttributes> _attrs;
    ComPtr<IMFMediaEventQueue> _queue;
    ComPtr<IMFPresentationDescriptor> _pd;
    ComPtr<Stream> _stream;

    HRESULT Init(IMFAttributes* activatorAttrs)
    {
        RIF(MFCreateAttributes(&_attrs, 4));
        if (activatorAttrs) RIF(activatorAttrs->CopyAllItems(_attrs.Get()));
        _stream.Attach(new (std::nothrow) Stream());
        if (!_stream) return E_OUTOFMEMORY;
        RIF(_stream->Init(this));
        IMFStreamDescriptor* sd = _stream->_desc.Get();
        RIF(MFCreatePresentationDescriptor(1, &sd, &_pd));
        RIF(_pd->SelectStream(0));
        return MFCreateEventQueue(&_queue);
    }

    STDMETHODIMP QueryInterface(REFIID riid, void** ppv) override
    {
        if (!ppv) return E_POINTER;
        if (riid == __uuidof(IUnknown) || riid == __uuidof(IMFMediaEventGenerator) || riid == __uuidof(IMFMediaSource) || riid == __uuidof(IMFMediaSourceEx))
            *ppv = static_cast<IMFMediaSourceEx*>(this);
        else if (riid == __uuidof(IMFAttributes)) *ppv = static_cast<IMFAttributes*>(this);
        else if (riid == __uuidof(IMFGetService)) *ppv = static_cast<IMFGetService*>(this);
        else if (riid == __uuidof(IKsControl)) *ppv = static_cast<IKsControl*>(this);
        else if (riid == __uuidof(IMFSampleAllocatorControl)) *ppv = static_cast<IMFSampleAllocatorControl*>(this);
        else { *ppv = nullptr; return E_NOINTERFACE; }
        AddRef();
        return S_OK;
    }
    FWD_ATTRS(_attrs)
    FWD_EVENTS
    KS_STUB

    // IMFMediaSource
    STDMETHODIMP CreatePresentationDescriptor(IMFPresentationDescriptor** pp) override
    {
        std::lock_guard<std::mutex> l(_m);
        if (!pp) return E_POINTER;
        if (!_pd) return MF_E_SHUTDOWN;
        return _pd->Clone(pp);
    }
    STDMETHODIMP GetCharacteristics(DWORD* c) override { if (!c) return E_POINTER; *c = MFMEDIASOURCE_IS_LIVE; return S_OK; }
    STDMETHODIMP Pause() override { return MF_E_INVALID_STATE_TRANSITION; }
    STDMETHODIMP Start(IMFPresentationDescriptor* pd, const GUID* fmt, const PROPVARIANT*) override
    {
        if (!pd) return E_POINTER;
        if (fmt && *fmt != GUID_NULL) return MF_E_UNSUPPORTED_TIME_FORMAT;
        ComPtr<Stream> stream; ComPtr<IMFMediaEventQueue> queue; ComPtr<IMFPresentationDescriptor> mypd;
        { std::lock_guard<std::mutex> l(_m); stream = _stream; queue = _queue; mypd = _pd; }
        if (!stream || !queue || !mypd) return MF_E_SHUTDOWN;
        BOOL selected = FALSE;
        ComPtr<IMFStreamDescriptor> sd;
        RIF(pd->GetStreamDescriptorByIndex(0, &selected, &sd));
        MF_STREAM_STATE st; stream->GetStreamState(&st);
        if (selected) {
            ComPtr<IMFMediaTypeHandler> h; ComPtr<IMFMediaType> type;
            RIF(sd->GetMediaTypeHandler(&h));
            RIF(h->GetCurrentMediaType(&type));
            RIF(queue->QueueEventParamUnk(st == MF_STREAM_STATE_RUNNING ? MEUpdatedStream : MENewStream, GUID_NULL, S_OK,
                static_cast<IMFMediaStream2*>(stream.Get())));
            RIF(stream->Start(type.Get()));
            mypd->SelectStream(0);
        } else if (st != MF_STREAM_STATE_STOPPED) {
            RIF(stream->Stop());
            mypd->DeselectStream(0);
        }
        PROPVARIANT t; PropVariantInit(&t); t.vt = VT_I8; t.hVal.QuadPart = MFGetSystemTime();
        return queue->QueueEventParamVar(MESourceStarted, GUID_NULL, S_OK, &t);
    }
    STDMETHODIMP Stop() override
    {
        ComPtr<Stream> stream; ComPtr<IMFMediaEventQueue> queue;
        { std::lock_guard<std::mutex> l(_m); stream = _stream; queue = _queue; }
        if (!stream || !queue) return MF_E_SHUTDOWN;
        RIF(stream->Stop());
        PROPVARIANT t; PropVariantInit(&t); t.vt = VT_I8; t.hVal.QuadPart = MFGetSystemTime();
        return queue->QueueEventParamVar(MESourceStopped, GUID_NULL, S_OK, &t);
    }
    STDMETHODIMP Shutdown() override
    {
        ComPtr<Stream> stream;
        {
            std::lock_guard<std::mutex> l(_m);
            if (!_queue) return MF_E_SHUTDOWN;
            _queue->Shutdown();
            _queue.Reset();
            stream.Swap(_stream);
            _pd.Reset();
        }
        if (stream) stream->Shutdown();
        return S_OK;
    }
    // IMFMediaSourceEx
    STDMETHODIMP GetSourceAttributes(IMFAttributes** pp) override { return QueryInterface(IID_PPV_ARGS(pp)); }
    STDMETHODIMP GetStreamAttributes(DWORD id, IMFAttributes** pp) override
    {
        std::lock_guard<std::mutex> l(_m);
        if (!pp) return E_POINTER;
        if (id != 0 || !_stream) return MF_E_INVALIDSTREAMNUMBER;
        return _stream->QueryInterface(IID_PPV_ARGS(pp));
    }
    STDMETHODIMP SetD3DManager(IUnknown*) override { return S_OK; } // CPU samples only
    // IMFGetService
    STDMETHODIMP GetService(REFGUID, REFIID, LPVOID* pp) override { if (pp) *pp = nullptr; return MF_E_UNSUPPORTED_SERVICE; }
    // IMFSampleAllocatorControl: the Frame Server hands us its allocator
    STDMETHODIMP SetDefaultAllocator(DWORD id, IUnknown* a) override
    {
        std::lock_guard<std::mutex> l(_m);
        if (!a) return E_POINTER;
        if (id != 0 || !_stream) return MF_E_INVALIDSTREAMNUMBER;
        std::lock_guard<std::mutex> l2(_stream->_m);
        _stream->_alloc.Reset();
        return a->QueryInterface(IID_PPV_ARGS(&_stream->_alloc));
    }
    STDMETHODIMP GetAllocatorUsage(DWORD id, DWORD* in, MFSampleAllocatorUsage* u) override
    {
        if (!in || !u) return E_POINTER;
        if (id != 0) return MF_E_INVALIDSTREAMNUMBER;
        *in = id; *u = MFSampleAllocatorUsage_UsesProvidedAllocator;
        return S_OK;
    }
};

// ---------- activator / factory ----------
struct Activator : IMFActivate
{
    COM_REF
    ComPtr<IMFAttributes> _attrs;
    ComPtr<Source> _source;
    std::mutex _m;

    HRESULT Init()
    {
        RIF(MFCreateAttributes(&_attrs, 2));
        RIF(_attrs->SetUINT32(MF_VIRTUALCAMERA_PROVIDE_ASSOCIATED_CAMERA_SOURCES, 1));
        return _attrs->SetGUID(MFT_TRANSFORM_CLSID_Attribute, CLSID_TelKam);
    }
    STDMETHODIMP QueryInterface(REFIID riid, void** ppv) override
    {
        if (!ppv) return E_POINTER;
        if (riid == __uuidof(IUnknown) || riid == __uuidof(IMFAttributes) || riid == __uuidof(IMFActivate)) *ppv = static_cast<IMFActivate*>(this);
        else { *ppv = nullptr; return E_NOINTERFACE; }
        AddRef();
        return S_OK;
    }
    FWD_ATTRS(_attrs)
    STDMETHODIMP ActivateObject(REFIID riid, void** ppv) override
    {
        std::lock_guard<std::mutex> l(_m);
        if (!ppv) return E_POINTER;
        *ppv = nullptr;
        if (!_source) {
            ComPtr<Source> s;
            s.Attach(new (std::nothrow) Source());
            if (!s) return E_OUTOFMEMORY;
            RIF(s->Init(_attrs.Get()));
            _source = s;
        }
        return _source->QueryInterface(riid, ppv);
    }
    STDMETHODIMP ShutdownObject() override { return S_OK; } // like VCamSample: the Frame Server calls Shutdown on the source itself
    STDMETHODIMP DetachObject() override { std::lock_guard<std::mutex> l(_m); _source.Reset(); return S_OK; }
};

struct Factory : IClassFactory
{
    STDMETHODIMP QueryInterface(REFIID riid, void** ppv) override
    {
        if (!ppv) return E_POINTER;
        if (riid == __uuidof(IUnknown) || riid == __uuidof(IClassFactory)) { *ppv = this; return S_OK; }
        *ppv = nullptr;
        return E_NOINTERFACE;
    }
    STDMETHODIMP_(ULONG) AddRef() override { return 2; }   // static object
    STDMETHODIMP_(ULONG) Release() override { return 1; }
    STDMETHODIMP CreateInstance(IUnknown* outer, REFIID riid, void** ppv) override
    {
        if (!ppv) return E_POINTER;
        *ppv = nullptr;
        if (outer) return CLASS_E_NOAGGREGATION;
        ComPtr<Activator> a;
        a.Attach(new (std::nothrow) Activator());
        if (!a) return E_OUTOFMEMORY;
        RIF(a->Init());
        return a->QueryInterface(riid, ppv);
    }
    STDMETHODIMP LockServer(BOOL) override { return S_OK; }
};
static Factory g_factory;

BOOL APIENTRY DllMain(HMODULE m, DWORD reason, LPVOID)
{
    if (reason == DLL_PROCESS_ATTACH) { g_module = m; DisableThreadLibraryCalls(m); }
    return TRUE;
}

STDAPI DllGetClassObject(REFCLSID clsid, REFIID riid, void** ppv)
{
    if (!ppv) return E_POINTER;
    *ppv = nullptr;
    if (clsid != CLSID_TelKam) return CLASS_E_CLASSNOTAVAILABLE;
    return g_factory.QueryInterface(riid, ppv);
}

STDAPI DllCanUnloadNow() { return S_FALSE; } // ponytail: never unload; the Frame Server service exits when idle anyway

// Must be HKLM: the Frame Server services cannot see HKCU (needs admin -> kur.ps1).
STDAPI DllRegisterServer()
{
    wchar_t path[MAX_PATH];
    if (!GetModuleFileNameW(g_module, path, MAX_PATH)) return HRESULT_FROM_WIN32(GetLastError());
    const wchar_t* key = L"Software\\Classes\\CLSID\\" TELKAM_CLSID_STR L"\\InprocServer32";
    LSTATUS e = RegSetKeyValueW(HKEY_LOCAL_MACHINE, key, nullptr, REG_SZ, path, (DWORD)(wcslen(path) + 1) * 2);
    if (!e) e = RegSetKeyValueW(HKEY_LOCAL_MACHINE, key, L"ThreadingModel", REG_SZ, L"Both", 10);
    return HRESULT_FROM_WIN32(e);
}

STDAPI DllUnregisterServer()
{
    LSTATUS e = RegDeleteTreeW(HKEY_LOCAL_MACHINE, L"Software\\Classes\\CLSID\\" TELKAM_CLSID_STR);
    return e == ERROR_FILE_NOT_FOUND ? S_OK : HRESULT_FROM_WIN32(e);
}
