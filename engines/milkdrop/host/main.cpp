#include "audio.h"
#include "plugin.h"
#include "runtime.h"

#ifdef MD2_ENGINE
#include "md2host.h"
#define ENGINE "md2-render"
#define ENGINE_ROOT "milkdrop225c"
#else
#define ENGINE "md3-render"
#define ENGINE_ROOT "milkdrop2"
#endif

#ifndef _WIN32
#include <SDL3/SDL.h>
#endif

#define STB_IMAGE_WRITE_IMPLEMENTATION
#include "stb_image_write.h"

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <string>
#include <vector>

CPlugin g_plugin;
HINSTANCE api_orig_hinstance = nullptr;
_locale_t g_use_C_locale = nullptr;
char keyMappings[8];

static const wchar_t separator = L'\\';

struct Options {
    std::string preset;
    std::string out = "frame.png";
    std::string audio = "pulse";
    std::string root;
    int frames = 120;
    int width = 640;
    int height = 360;
    double fps = 60;
    unsigned seed = 1;
    bool lenient = false;
    bool printState = false;
};

static const char usage[] =
    "usage: " ENGINE " -preset FILE.milk [-out frame.png] [-frames 120] [-size 640x360] [-fps 60]\n"
    "                  [-seed 1] [-audio silence|sine|pulse|FILE.s16] [-root DIR] [-lenient] [-print-state]\n"
    "\n"
    "Renders FILE.milk offline at a fixed timestep and writes the last frame as PNG.\n"
    "-root is the MilkDrop data directory holding data/*.fx and textures/ (default: " ENGINE_ROOT " next to the executable).\n"
    "-audio FILE reads raw signed 16-bit little-endian stereo PCM at 48 kHz.\n"
    "-lenient renders even when the preset reports errors (bad code, shader or texture).\n"
    "-print-state prints the final q1..q32, audio levels and time, for comparing runs across machines.\n";

static bool parse(int argc, char **argv, Options &o) {
    for (int i = 1; i < argc; i++) {
        std::string flag = argv[i];
        if (flag == "-lenient") {
            o.lenient = true;
            continue;
        }
        if (flag == "-print-state") {
            o.printState = true;
            continue;
        }
        if (i + 1 >= argc)
            return false;
        std::string value = argv[++i];
        if (flag == "-preset")
            o.preset = value;
        else if (flag == "-out")
            o.out = value;
        else if (flag == "-audio")
            o.audio = value;
        else if (flag == "-root")
            o.root = value;
        else if (flag == "-frames")
            o.frames = std::atoi(value.c_str());
        else if (flag == "-fps")
            o.fps = std::atof(value.c_str());
        else if (flag == "-seed")
            o.seed = static_cast<unsigned>(std::strtoul(value.c_str(), nullptr, 10));
        else if (flag == "-size") {
            if (std::sscanf(value.c_str(), "%dx%d", &o.width, &o.height) != 2)
                return false;
        } else
            return false;
    }
    return !o.preset.empty() && o.frames > 0 && o.width >= 16 && o.height >= 16 && o.fps > 0;
}

static std::wstring widen(const std::string &s) {
    int n = MultiByteToWideChar(CP_ACP, 0, s.c_str(), -1, nullptr, 0);
    std::wstring out(n, L'\0');
    MultiByteToWideChar(CP_ACP, 0, s.c_str(), -1, &out[0], n);
    out.resize(wcslen(out.c_str()));
    return out;
}

static std::string narrow(const std::wstring &s) {
    int n = WideCharToMultiByte(CP_UTF8, 0, s.c_str(), -1, nullptr, 0, nullptr, nullptr);
    std::string out(n, '\0');
    WideCharToMultiByte(CP_UTF8, 0, s.c_str(), -1, &out[0], n, nullptr, nullptr);
    out.resize(strlen(out.c_str()));
    return out;
}

static std::wstring milkdropPath(std::wstring path) {
    std::replace(path.begin(), path.end(), L'/', L'\\');
    return path;
}

static std::wstring withSeparator(std::wstring dir) {
    if (!dir.empty() && dir.back() != L'/' && dir.back() != L'\\')
        dir += separator;
    return dir;
}

static std::wstring directoryOf(const std::wstring &path) {
    size_t slash = path.find_last_of(L"/\\");
    return slash == std::wstring::npos ? std::wstring(L".") + separator : path.substr(0, slash + 1);
}

static std::wstring defaultRoot() {
    wchar_t exe[MAX_PATH];
    GetModuleFileNameW(nullptr, exe, MAX_PATH);
    return directoryOf(exe) + widen(ENGINE_ROOT);
}

class Window {
public:
    bool create(int width, int height) {
#ifdef _WIN32
        WNDCLASSW wc = {};
        wc.lpfnWndProc = DefWindowProcW;
        wc.hInstance = GetModuleHandleW(nullptr);
        wc.lpszClassName = L"" ENGINE;
        RegisterClassW(&wc);
        handle = CreateWindowW(wc.lpszClassName, L"" ENGINE, WS_OVERLAPPEDWINDOW, 0, 0, width, height, nullptr, nullptr, wc.hInstance, nullptr);
        if (!handle)
            std::fprintf(stderr, ENGINE ": CreateWindow failed: %lu\n", GetLastError());
        return handle != nullptr;
#else
        if (!SDL_Init(SDL_INIT_VIDEO)) {
            std::fprintf(stderr, ENGINE ": SDL_Init: %s\n", SDL_GetError());
            return false;
        }
        window = SDL_CreateWindow(ENGINE, width, height, SDL_WINDOW_VULKAN | SDL_WINDOW_HIDDEN);
        if (!window)
            std::fprintf(stderr, ENGINE ": SDL_CreateWindow: %s\n", SDL_GetError());
        handle = reinterpret_cast<HWND>(window);
        return window != nullptr;
#endif
    }

    ~Window() {
#ifdef _WIN32
        if (handle)
            DestroyWindow(handle);
#else
        if (window)
            SDL_DestroyWindow(window);
        SDL_Quit();
#endif
    }

    HWND handle = nullptr;

private:
#ifndef _WIN32
    SDL_Window *window = nullptr;
#endif
};

static bool writePng(IDirect3DDevice9 *device, const std::string &path) {
    IDirect3DSurface9 *back = nullptr, *copy = nullptr;
    if (FAILED(device->GetBackBuffer(0, 0, D3DBACKBUFFER_TYPE_MONO, &back)))
        return false;
    D3DSURFACE_DESC desc;
    back->GetDesc(&desc);
    bool ok = SUCCEEDED(device->CreateOffscreenPlainSurface(desc.Width, desc.Height, desc.Format, D3DPOOL_SYSTEMMEM, &copy, nullptr)) &&
              SUCCEEDED(device->GetRenderTargetData(back, copy));
    D3DLOCKED_RECT locked;
    if (ok && SUCCEEDED(copy->LockRect(&locked, nullptr, D3DLOCK_READONLY))) {
        std::vector<unsigned char> rgb(size_t(desc.Width) * desc.Height * 3);
        for (UINT y = 0; y < desc.Height; y++) {
            const auto *row = reinterpret_cast<const DWORD *>(static_cast<const BYTE *>(locked.pBits) + size_t(y) * locked.Pitch);
            for (UINT x = 0; x < desc.Width; x++) {
                unsigned char *o = &rgb[(size_t(y) * desc.Width + x) * 3];
                o[0] = (row[x] >> 16) & 0xff;
                o[1] = (row[x] >> 8) & 0xff;
                o[2] = row[x] & 0xff;
            }
        }
        copy->UnlockRect();
        ok = stbi_write_png(path.c_str(), desc.Width, desc.Height, 3, rgb.data(), desc.Width * 3) != 0;
    } else {
        ok = false;
    }
    if (copy)
        copy->Release();
    back->Release();
    return ok;
}

#ifdef _WIN32
static LONG WINAPI reportCrash(EXCEPTION_POINTERS *info) {
    auto base = reinterpret_cast<uintptr_t>(GetModuleHandleW(nullptr));
    auto address = reinterpret_cast<uintptr_t>(info->ExceptionRecord->ExceptionAddress);
    std::fprintf(stderr, ENGINE ": crashed with exception 0x%08lx at " ENGINE ".exe+0x%llx\n", info->ExceptionRecord->ExceptionCode,
                 static_cast<unsigned long long>(address - base));
    std::fflush(stderr);
    return EXCEPTION_EXECUTE_HANDLER;
}
#endif

static void printState() {
    for (int i = 0; i < NUM_Q_VAR; i++)
        std::printf("q%d=%.17g\n", i + 1, *g_plugin.m_pState->var_pf_q[i]);
    for (int i = 0; i < 3; i++)
        std::printf("imm%d=%.9g avg%d=%.9g\n", i, g_plugin.mysound.imm[i], i, g_plugin.mysound.avg[i]);
    std::printf("rand_frame=%.9g,%.9g,%.9g,%.9g time=%.9g\n", g_plugin.m_rand_frame.x, g_plugin.m_rand_frame.y, g_plugin.m_rand_frame.z,
                g_plugin.m_rand_frame.w, g_plugin.GetTime());
}

static D3DPRESENT_PARAMETERS presentParameters(const Options &o, HWND window) {
    D3DPRESENT_PARAMETERS pp = {};
    pp.BackBufferWidth = o.width;
    pp.BackBufferHeight = o.height;
    pp.BackBufferFormat = D3DFMT_X8R8G8B8;
    pp.BackBufferCount = 1;
    pp.SwapEffect = D3DSWAPEFFECT_COPY;
    pp.hDeviceWindow = window;
    pp.Windowed = TRUE;
    pp.EnableAutoDepthStencil = TRUE;
    pp.AutoDepthStencilFormat = D3DFMT_D24X8;
    pp.PresentationInterval = D3DPRESENT_INTERVAL_IMMEDIATE;
    return pp;
}

static void configure(const Options &o, const std::wstring &root, const std::wstring &preset) {
    g_plugin.m_fixed_frame_time = static_cast<float>(1.0 / o.fps);
    g_plugin.m_bInitialPresetSelected = true;
    g_plugin.m_bSongTitleAnims = false;
    g_plugin.m_bHardCutsDisabled = true;
    g_plugin.m_fTimeBetweenPresets = 1e6f;
    g_plugin.m_fTimeBetweenPresetsRand = 0;
    g_plugin.m_fTimeBetweenRandomSongTitles = -1;
    g_plugin.m_fTimeBetweenRandomCustomMsgs = -1;
#ifdef MD2_ENGINE
    g_plugin.m_bPreventScollLockHandling = true;
#endif
    lstrcpynW(g_plugin.m_szMilkdrop2Path, root.c_str(), MAX_PATH);
    lstrcpynW(g_plugin.m_szPresetDir, directoryOf(preset).c_str(), MAX_PATH);
}

static bool initialize(IDirect3DDevice9 *device, D3DPRESENT_PARAMETERS *pp, HWND window, const Options &o) {
#ifdef MD2_ENGINE
    md2_set_host_device(device, pp, window);
    return g_plugin.PluginInitialize();
#else
    return g_plugin.PluginInitialize(device, pp, window, o.width, o.height);
#endif
}

static int reportErrors(bool lenient) {
    int failures = 0;
    for (const ErrorMsg &e : g_plugin.m_errors) {
        bool fatal = e.category == ERR_PRESET && !lenient;
        std::fprintf(stderr, ENGINE ": %s: %s\n", fatal ? "error" : "warning", narrow(e.msg.c_str()).c_str());
        failures += fatal;
    }
    g_plugin.ClearErrors();
    return failures;
}

int main(int argc, char **argv) {
#ifdef _WIN32
    SetUnhandledExceptionFilter(reportCrash);
#endif
    Options o;
    if (!parse(argc, argv, o)) {
        std::fputs(usage, stderr);
        return 64;
    }

    AudioSource audio;
    std::string audioError;
    if (!audio.open(o.audio, audioError)) {
        std::fprintf(stderr, ENGINE ": %s\n", audioError.c_str());
        return 66;
    }

    std::wstring preset = milkdropPath(widen(o.preset));
    if (GetFileAttributesW(preset.c_str()) == INVALID_FILE_ATTRIBUTES) {
        std::fprintf(stderr, ENGINE ": preset not found: %s\n", o.preset.c_str());
        return 66;
    }
    std::wstring root = withSeparator(milkdropPath(o.root.empty() ? defaultRoot() : widen(o.root)));
    if (GetFileAttributesW((root + L"data" + separator + L"include.fx").c_str()) == INVALID_FILE_ATTRIBUTES) {
        std::fprintf(stderr, ENGINE ": %sdata/include.fx not found; pass -root\n", narrow(root).c_str());
        return 66;
    }

    Window window;
    if (!window.create(o.width, o.height))
        return 70;
    IDirect3D9 *d3d = Direct3DCreate9(D3D_SDK_VERSION);
    if (!d3d) {
        std::fprintf(stderr, ENGINE ": Direct3DCreate9 failed\n");
        return 70;
    }
    D3DPRESENT_PARAMETERS pp = presentParameters(o, window.handle);
    IDirect3DDevice9 *device = nullptr;
    HRESULT hr = d3d->CreateDevice(D3DADAPTER_DEFAULT, D3DDEVTYPE_HAL, window.handle, D3DCREATE_HARDWARE_VERTEXPROCESSING | D3DCREATE_FPU_PRESERVE, &pp, &device);
    if (FAILED(hr)) {
        std::fprintf(stderr, ENGINE ": CreateDevice failed: 0x%08x\n", static_cast<unsigned>(hr));
        d3d->Release();
        return 70;
    }

    srand(o.seed);
    md3_set_clock(0);
    g_plugin.PluginPreInitialize(nullptr, nullptr);
    configure(o, root, preset);

    int status = 0;
    if (!initialize(device, &pp, window.handle, o)) {
        std::fprintf(stderr, ENGINE ": MilkDrop failed to initialize\n");
        reportErrors(true);
        status = 70;
    } else {
        reportErrors(true);
        g_plugin.LoadPreset(preset.c_str(), 0.0f);
        if (reportErrors(o.lenient)) {
            std::fprintf(stderr, ENGINE ": preset failed to load: %s\n", o.preset.c_str());
            status = 65;
        }
    }

    unsigned char left[AudioSource::windowSize], right[AudioSource::windowSize];
    for (int frame = 0; !status && frame < o.frames; frame++) {
        double now = (frame + 1) / o.fps;
        md3_set_clock(now);
        audio.window(std::llround(now * AudioSource::sampleRate), left, right);
        if (!g_plugin.PluginRender(left, right)) {
            std::fprintf(stderr, ENGINE ": render failed at frame %d\n", frame);
            status = 70;
        }
    }

    if (!status && o.printState)
        printState();
    if (!status && !writePng(device, o.out)) {
        std::fprintf(stderr, ENGINE ": could not write %s\n", o.out.c_str());
        status = 73;
    }

    g_plugin.PluginQuit();
    device->Release();
    d3d->Release();
    return status;
}
