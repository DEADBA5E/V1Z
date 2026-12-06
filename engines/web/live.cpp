#include "audio.h"
#include "md2host.h"
#include "plugin.h"
#include "record.h"
#include "runtime.h"
#include "webgpu.h"

#include <emscripten/emscripten.h>

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <string>

CPlugin g_plugin;
HINSTANCE api_orig_hinstance = nullptr;
_locale_t g_use_C_locale = nullptr;
char keyMappings[8];

extern "C" HRESULT WINAPI d3dx_compile_shader(const char *source, UINT length, const D3DXMACRO *defines, ID3DXInclude *include, const char *entry, const char *profile,
                                              DWORD flags, ID3DXBuffer **shader, ID3DXBuffer **errors, ID3DXConstantTable **table);

HRESULT WINAPI D3DXCompileShader(const char *source, UINT length, const D3DXMACRO *defines, ID3DXInclude *include, const char *entry, const char *profile,
                                 DWORD flags, ID3DXBuffer **shader, ID3DXBuffer **errors, ID3DXConstantTable **table) {
    return d3dx_compile_shader(source, length, defines, include, entry, profile, flags, shader, errors, table);
}

static std::wstring widen(const std::string &s) {
    int n = MultiByteToWideChar(CP_ACP, 0, s.c_str(), -1, nullptr, 0);
    std::wstring out(n, L'\0');
    MultiByteToWideChar(CP_ACP, 0, s.c_str(), -1, &out[0], n);
    out.resize(wcslen(out.c_str()));
    std::replace(out.begin(), out.end(), L'/', L'\\');
    return out;
}

static std::string narrow(const std::wstring &s) {
    int n = WideCharToMultiByte(CP_UTF8, 0, s.c_str(), -1, nullptr, 0, nullptr, nullptr);
    std::string out(n, '\0');
    WideCharToMultiByte(CP_UTF8, 0, s.c_str(), -1, &out[0], n, nullptr, nullptr);
    out.resize(strlen(out.c_str()));
    return out;
}

static std::wstring directoryOf(const std::wstring &path) {
    size_t slash = path.find_last_of(L"\\");
    return slash == std::wstring::npos ? std::wstring(L".\\") : path.substr(0, slash + 1);
}

static Device *device;
static AudioSource fixture;

static int reportErrors() {
    int failures = 0;
    for (const ErrorMsg &e : g_plugin.m_errors) {
        std::fprintf(stderr, "md2-live: %s\n", narrow(e.msg.c_str()).c_str());
        failures += e.category == ERR_PRESET;
    }
    g_plugin.ClearErrors();
    return failures;
}

extern "C" EMSCRIPTEN_KEEPALIVE int live_start(const char *root, int width, int height, unsigned seed) {
    std::string error;
    fixture.open("pulse", error);
    std::wstring dir = widen(root);
    if (dir.back() != L'\\')
        dir += L'\\';

    static D3DPRESENT_PARAMETERS pp = {};
    pp.BackBufferWidth = width;
    pp.BackBufferHeight = height;
    pp.BackBufferFormat = D3DFMT_X8R8G8B8;
    pp.BackBufferCount = 1;
    pp.SwapEffect = D3DSWAPEFFECT_COPY;
    pp.Windowed = TRUE;
    pp.EnableAutoDepthStencil = TRUE;
    pp.AutoDepthStencilFormat = D3DFMT_D24X8;
    pp.PresentationInterval = D3DPRESENT_INTERVAL_IMMEDIATE;

    auto *d3d = new Direct3D(webgpu_backend(false));
    IDirect3DDevice9 *created = nullptr;
    d3d->CreateDevice(D3DADAPTER_DEFAULT, D3DDEVTYPE_HAL, nullptr, 0, &pp, &created);
    device = static_cast<Device *>(created);

    srand(seed);
    md3_set_clock(0);
    g_plugin.PluginPreInitialize(nullptr, nullptr);
    g_plugin.m_bInitialPresetSelected = true;
    g_plugin.m_bSongTitleAnims = false;
    g_plugin.m_bHardCutsDisabled = true;
    g_plugin.m_fTimeBetweenPresets = 1e6f;
    g_plugin.m_fTimeBetweenPresetsRand = 0;
    g_plugin.m_fTimeBetweenRandomSongTitles = -1;
    g_plugin.m_fTimeBetweenRandomCustomMsgs = -1;
    g_plugin.m_bPreventScollLockHandling = true;
    lstrcpynW(g_plugin.m_szMilkdrop2Path, dir.c_str(), MAX_PATH);
    md2_set_host_device(created, &pp, nullptr);
    if (!g_plugin.PluginInitialize()) {
        reportErrors();
        return 70;
    }
    reportErrors();
    struct Limits : CPlugin {
        static void off(CPlugin &p) { p.*(&Limits::m_max_fps_w) = p.*(&Limits::m_max_fps_fs) = p.*(&Limits::m_max_fps_dm) = 0; }
    };
    Limits::off(g_plugin);
    return 0;
}

extern "C" EMSCRIPTEN_KEEPALIVE int live_load(const char *preset, float blendSeconds) {
    std::wstring path = widen(preset);
    lstrcpynW(g_plugin.m_szPresetDir, directoryOf(path).c_str(), MAX_PATH);
    g_plugin.LoadPreset(path.c_str(), blendSeconds);
    return reportErrors() ? 65 : 0;
}

static float levels[8];

static void measure(const unsigned char *left, const unsigned char *right) {
    int peak = 0;
    double sum = 0;
    for (const unsigned char *channel : {left, right})
        for (int i = 0; i < AudioSource::windowSize; i++) {
            int s = static_cast<signed char>(channel[i]);
            peak = (std::max)(peak, std::abs(s));
            sum += s * s;
        }
    levels[0] = peak / 128.0f;
    levels[1] = float(std::sqrt(sum / (2 * AudioSource::windowSize)) / 128.0);
    for (int i = 0; i < 3; i++) {
        levels[2 + i] = g_plugin.mysound.imm_rel[i];
        levels[5 + i] = g_plugin.mysound.avg_rel[i];
    }
}

extern "C" EMSCRIPTEN_KEEPALIVE const float *live_levels() {
    return levels;
}

extern "C" EMSCRIPTEN_KEEPALIVE int live_frame(double now, const unsigned char *left, const unsigned char *right) {
    unsigned char fl[AudioSource::windowSize], fr[AudioSource::windowSize];
    if (!left) {
        fixture.window(std::llround(now * AudioSource::sampleRate), fl, fr);
        left = fl;
        right = fr;
    }
    md3_set_clock(now);
    if (!g_plugin.PluginRender(const_cast<unsigned char *>(left), const_cast<unsigned char *>(right)))
        return 70;
    measure(left, right);
    webgpu_write_frame(device, nullptr);
    return reportErrors() ? 65 : 0;
}
