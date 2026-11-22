// TelKam shared-memory contract (v2: slots up to 3840x2160; v1 was 1920x1080, a writer must check slotSize). Writer = panel / telkam-host --test, reader = TelKamVCam.dll.
//
// Name:    Global\TelKamFrame  (session-0 visible; the Frame Server runs as LocalService in session 0)
// Creator: the DLL inside the Frame Server (LocalService has SeCreateGlobalPrivilege, a normal user does not).
//          It exists only after some app has opened the "TelKam" camera at least once since the Frame
//          Server started. The writer must retry OpenFileMapping("Global\TelKamFrame",
//          FILE_MAP_READ|FILE_MAP_WRITE) about once per second until it succeeds, then keep the handle open
//          (holding it keeps the object alive across camera stop/start).
//          C#: MemoryMappedFile.OpenExisting(@"Global\TelKamFrame", MemoryMappedFileRights.ReadWrite).
// ACL:     SYSTEM, LocalService, Administrators: all; Interactive users: read+write; low integrity label.
//
// Layout (little endian, x64):
//   [0, 4096)                       TelKamHeader (rest zero)
//   [4096, 4096+slotSize)           slot 0 frame bytes
//   [4096+slotSize, 4096+2*slotSize) slot 1 frame bytes
// Frame bytes: NV12, tightly packed: Y plane width*height bytes, then interleaved UV plane width*height/2
// bytes (stride == width). width/height even, width*height*3/2 <= slotSize. Any size up to 3840x2160 is
// accepted; the DLL scales (nearest neighbour) to whatever resolution the app negotiated.
//
// Writer protocol (double buffer + sequence):
//   s = seq; i = (s + 1) & 1;
//   write frame into slot i; fill slots[i] = {width, height, TELKAM_FOURCC_NV12, 0, QPC now, frameNo};
//   publish: seq = s + 1  (release store: InterlockedExchange64 / C# Interlocked.Exchange or Volatile.Write)
// Reader (DLL): s = seq; copy slot (s & 1); if seq changed during the copy, retry once.
// The newest slot's qpc older than 1 s (QueryPerformanceCounter, system-wide) => "TelKam - BAGLANTI YOK" card.
// readCount is incremented by the DLL for every frame it delivers (lets the panel see the camera is in use).
#pragma once
#include <stdint.h>

#define TELKAM_MAP_NAME     L"Global\\TelKamFrame"
#define TELKAM_MAGIC        0x4D414B54u  // "TKAM"
#define TELKAM_VERSION      2u
#define TELKAM_HEADER_SIZE  4096u
#define TELKAM_MAX_W        3840u
#define TELKAM_MAX_H        2160u
#define TELKAM_SLOT_SIZE    (TELKAM_MAX_W * TELKAM_MAX_H * 3u / 2u)
#define TELKAM_MAP_SIZE     (TELKAM_HEADER_SIZE + 2u * TELKAM_SLOT_SIZE)
#define TELKAM_FOURCC_NV12  0x3231564Eu  // "NV12"
#define TELKAM_STALE_MS     1000

// {E496FA53-5A62-4F67-A155-F668356D0CD6}
#define TELKAM_CLSID_STR    L"{E496FA53-5A62-4F67-A155-F668356D0CD6}"
#define TELKAM_CAMERA_NAME  L"Odak"

#pragma pack(push, 8)
struct TelKamSlot {        // 32 bytes
    uint32_t width;        // +0
    uint32_t height;       // +4
    uint32_t format;       // +8  TELKAM_FOURCC_NV12
    uint32_t reserved;     // +12
    int64_t  qpc;          // +16 QueryPerformanceCounter when the frame was finished
    int64_t  frameNo;      // +24 writer's own counter (informational)
};

struct TelKamHeader {      // offsets
    uint32_t magic;        // 0   set by the DLL on creation
    uint32_t version;      // 4
    uint32_t headerSize;   // 8   = TELKAM_HEADER_SIZE (slot 0 offset)
    uint32_t slotSize;     // 12  = TELKAM_SLOT_SIZE
    volatile int64_t seq;  // 16  frames published; newest frame is in slot (seq & 1); 0 = none yet
    volatile int64_t readCount; // 24 frames delivered by the DLL
    uint32_t fpsNum;       // 32  writer's nominal fps (informational)
    uint32_t fpsDen;       // 36
    TelKamSlot slots[2];   // 40, 72
};
#pragma pack(pop)
static_assert(sizeof(TelKamSlot) == 32, "slot layout");
static_assert(sizeof(TelKamHeader) == 104, "header layout");
