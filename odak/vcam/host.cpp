// telkam-host.exe - creates the "TelKam" virtual camera and keeps it alive while running.
//   telkam-host            camera only (Ctrl+C removes it)
//   telkam-host --test     camera + moving test pattern written to shared memory at 30 fps
//   telkam-host --test --no-cam   pattern writer only (for in-process tests, see vcam-test --inproc)
//   telkam-host --remove   remove a leftover TelKam camera
// Test pattern (1920x1080 NV12): 8 colour bars scrolling 8 px/frame; 16 counter blocks (64x64, at
// x = 64 + i*80, y = 64), block i white if bit i of the frame number is set, else black.
#include <windows.h>
#include <mfapi.h>
#include <mfvirtualcamera.h>
#include <stdio.h>
#include <string.h>
#include "shared.h"

static HANDLE g_quit;
static BOOL WINAPI OnCtrl(DWORD) { SetEvent(g_quit); return TRUE; }

static const wchar_t* MapName()
{
    static wchar_t name[128];
    if (!GetEnvironmentVariableW(L"TELKAM_MAP", name, 128)) wcscpy_s(name, TELKAM_MAP_NAME);
    return name;
}

static void DrawPattern(BYTE* f, UINT w, UINT h, int64_t n)
{
    static const BYTE bars[8][3] = { {180,128,128}, {162,44,142}, {131,156,44}, {112,72,58},
                                     {84,184,198}, {65,100,212}, {35,212,114}, {16,128,128} };
    UINT bw = w / 8, shift = (UINT)((n * 8) % w);
    BYTE* uv = f + w * h;
    for (UINT x = 0; x < w; x++) { // first Y row and first UV row, then copied down
        const BYTE* c = bars[((x + shift) % w) / bw % 8];
        f[x] = c[0];
        uv[x] = c[1 + (x & 1)];
    }
    for (UINT y = 1; y < h; y++) memcpy(f + y * w, f, w);
    for (UINT y = 1; y < h / 2; y++) memcpy(uv + y * w, uv, w);
    for (UINT i = 0; i < 16; i++) {
        BYTE v = ((n >> i) & 1) ? 235 : 16;
        UINT x0 = 64 + i * 80;
        for (UINT y = 64; y < 128; y++) memset(f + y * w + x0, v, 64);
        for (UINT y = 32; y < 64; y++) memset(uv + y * w + x0, 128, 64);
    }
}

static void RunWriter()
{
    const UINT w = 1920, h = 1080;
    HANDLE map = nullptr; BYTE* base = nullptr;
    HANDLE timer = CreateWaitableTimerExW(nullptr, nullptr, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS);
    LARGE_INTEGER f, t; QueryPerformanceFrequency(&f); QueryPerformanceCounter(&t);
    LONGLONG due = t.QuadPart, interval = f.QuadPart / 30, lastLog = 0;
    for (int64_t n = 0; WaitForSingleObject(g_quit, 0) != WAIT_OBJECT_0; n++) {
        if (!base && n % 30 == 0) { // retry once a second: the mapping appears when an app opens the camera
            map = OpenFileMappingW(FILE_MAP_READ | FILE_MAP_WRITE, FALSE, MapName());
            if (map) {
                base = (BYTE*)MapViewOfFile(map, FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, TELKAM_MAP_SIZE);
                if (!base || ((TelKamHeader*)base)->magic != TELKAM_MAGIC) {
                    if (base) UnmapViewOfFile(base);
                    CloseHandle(map); map = nullptr; base = nullptr;
                } else wprintf(L"Paylasimli bellege baglandi: %s\n", MapName());
            }
        }
        if (base) {
            auto hdr = (TelKamHeader*)base;
            int64_t s = hdr->seq, i = (s + 1) & 1;
            DrawPattern(base + TELKAM_HEADER_SIZE + i * TELKAM_SLOT_SIZE, w, h, n);
            LARGE_INTEGER now; QueryPerformanceCounter(&now);
            hdr->fpsNum = 30; hdr->fpsDen = 1;
            hdr->slots[i] = { w, h, TELKAM_FOURCC_NV12, 0, now.QuadPart, n };
            InterlockedExchange64(&hdr->seq, s + 1);
            if (now.QuadPart - lastLog > f.QuadPart * 5) {
                lastLog = now.QuadPart;
                wprintf(L"kare %lld, kamera okumasi %lld\n", n, hdr->readCount);
            }
        }
        due += interval;
        QueryPerformanceCounter(&t);
        if (due > t.QuadPart) {
            LARGE_INTEGER rel; rel.QuadPart = -((due - t.QuadPart) * 10000000 / f.QuadPart);
            SetWaitableTimer(timer, &rel, 0, nullptr, nullptr, FALSE);
            HANDLE hs[2] = { g_quit, timer };
            WaitForMultipleObjects(2, hs, FALSE, 1000);
        } else due = t.QuadPart;
    }
    if (base) UnmapViewOfFile(base);
    if (map) CloseHandle(map);
}

int wmain(int argc, wchar_t** argv)
{
    bool test = false, noCam = false, remove = false;
    for (int i = 1; i < argc; i++) {
        if (!_wcsicmp(argv[i], L"--test")) test = true;
        else if (!_wcsicmp(argv[i], L"--no-cam")) noCam = true;
        else if (!_wcsicmp(argv[i], L"--remove")) remove = true;
        else { wprintf(L"kullanim: telkam-host [--test] [--no-cam] | --remove\n"); return 2; }
    }
    g_quit = CreateEventW(nullptr, TRUE, FALSE, nullptr);
    SetConsoleCtrlHandler(OnCtrl, TRUE);
    CoInitializeEx(nullptr, COINIT_MULTITHREADED);
    MFStartup(MF_VERSION);

    IMFVirtualCamera* cam = nullptr;
    HRESULT hr = S_OK;
    if (!noCam) {
        hr = MFCreateVirtualCamera(MFVirtualCameraType_SoftwareCameraSource, MFVirtualCameraLifetime_Session,
            MFVirtualCameraAccess_CurrentUser, TELKAM_CAMERA_NAME, TELKAM_CLSID_STR, nullptr, 0, &cam);
        if (SUCCEEDED(hr) && remove) {
            hr = cam->Remove();
            wprintf(L"Kaldir: 0x%08X\n", hr);
            cam->Release();
            MFShutdown();
            return FAILED(hr);
        }
        if (SUCCEEDED(hr)) hr = cam->Start(nullptr);
        if (FAILED(hr)) {
            wprintf(L"Sanal kamera baslatilamadi: 0x%08X (DLL kayitli mi? yonetici olarak kur.ps1)\n", hr);
            if (cam) cam->Release();
            MFShutdown();
            return 1;
        }
        wprintf(L"Odak kamerasi hazir. Cikmak icin Ctrl+C.\n");
    }
    if (test) RunWriter();
    else WaitForSingleObject(g_quit, INFINITE);

    if (cam) {
        // like VCamSample: Remove() only, no Shutdown() (double source shutdown blocks removal)
        hr = cam->Remove();
        wprintf(L"Kamera kaldirildi: 0x%08X\n", hr);
        cam->Release();
    }
    MFShutdown();
    return 0;
}
