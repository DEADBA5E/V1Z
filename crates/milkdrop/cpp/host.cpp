#include "audio.h"
#include "bridge.h"
#include "compiler.h"
#include "device.h"
#include "md2host.h"
#include "plugin.h"
#include "runtime.h"

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <string>

CPlugin g_plugin;
HINSTANCE api_orig_hinstance = nullptr;
_locale_t g_use_C_locale = nullptr;
char keyMappings[8];

uint32_t bridge_backbuffer(Device *device);

static std::wstring widen(const std::string &s) {
    int n = MultiByteToWideChar(CP_UTF8, 0, s.c_str(), -1, nullptr, 0);
    std::wstring out(n, L'\0');
    MultiByteToWideChar(CP_UTF8, 0, s.c_str(), -1, &out[0], n);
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

typedef void (*md_log_fn)(void *ud, int fatal, const char *text);

static Device *device;
static AudioSource fixture;
static D3DPRESENT_PARAMETERS pp;
static md_log_fn logger;
static void *loggerData;
static float levels[3];

static int reportErrors() {
    int failures = 0;
    for (const ErrorMsg &e : g_plugin.m_errors) {
        bool fatal = e.category == ERR_PRESET;
        if (logger)
            logger(loggerData, fatal, narrow(e.msg.c_str()).c_str());
        failures += fatal;
    }
    g_plugin.ClearErrors();
    return failures;
}

extern "C" {

size_t md_gpu_draw_size() {
    return sizeof(GpuDraw);
}

void md_set_logger(md_log_fn fn, void *ud) {
    logger = fn;
    loggerData = ud;
}

int md_start(void *gpu, const char *root, const char *presetDir, int width, int height, unsigned seed, double fixedFps, double patience, int mesh) {
    bridge_set_context(gpu);
    std::string error;
    fixture.open("pulse", error);
    std::wstring dir = widen(root);
    if (dir.empty() || dir.back() != L'\\')
        dir += L'\\';

    pp = {};
    pp.BackBufferWidth = width;
    pp.BackBufferHeight = height;
    pp.BackBufferFormat = D3DFMT_X8R8G8B8;
    pp.BackBufferCount = 1;
    pp.SwapEffect = D3DSWAPEFFECT_COPY;
    pp.Windowed = TRUE;
    pp.EnableAutoDepthStencil = TRUE;
    pp.AutoDepthStencilFormat = D3DFMT_D24X8;
    pp.PresentationInterval = D3DPRESENT_INTERVAL_IMMEDIATE;

    auto *d3d = new Direct3D(bridge_backend());
    IDirect3DDevice9 *created = nullptr;
    d3d->CreateDevice(D3DADAPTER_DEFAULT, D3DDEVTYPE_HAL, nullptr, 0, &pp, &created);
    device = static_cast<Device *>(created);

    srand(seed);
    md3_set_clock(0);
    g_plugin.PluginPreInitialize(nullptr, nullptr);
    compiler_patience(fixedFps > 0 ? 0 : patience);
    if (fixedFps > 0)
        g_plugin.m_fixed_frame_time = static_cast<float>(1.0 / fixedFps);
    g_plugin.m_bInitialPresetSelected = true;
    g_plugin.m_bSongTitleAnims = false;
    g_plugin.m_bHardCutsDisabled = true;
    g_plugin.m_fTimeBetweenPresets = 1e6f;
    g_plugin.m_fTimeBetweenPresetsRand = 0;
    g_plugin.m_fTimeBetweenRandomSongTitles = -1;
    g_plugin.m_fTimeBetweenRandomCustomMsgs = -1;
    g_plugin.m_bPreventScollLockHandling = true;
    lstrcpynW(g_plugin.m_szMilkdrop2Path, dir.c_str(), MAX_PATH);
    if (presetDir && *presetDir) {
        std::wstring pd = widen(presetDir);
        if (pd.back() != L'\\')
            pd += L'\\';
        lstrcpynW(g_plugin.m_szPresetDir, pd.c_str(), MAX_PATH);
    }
    struct Grid : CPlugin {
        static void set(CPlugin &p, int w) {
            p.*(&Grid::m_nGridX) = std::clamp(w, 8, MAX_GRID_X);
            p.*(&Grid::m_nGridY) = p.*(&Grid::m_nGridX) * 3 / 4;
        }
    };
    Grid::set(g_plugin, mesh);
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

int md_load(void *gpu, const char *preset, float blendSeconds) {
    bridge_set_context(gpu);
    std::wstring path = widen(preset);
    lstrcpynW(g_plugin.m_szPresetDir, directoryOf(path).c_str(), MAX_PATH);
    g_plugin.LoadPreset(path.c_str(), blendSeconds);
    return reportErrors() ? 65 : 0;
}

struct Window {
    unsigned char l[AudioSource::windowSize], r[AudioSource::windowSize];
    Window(double now, const unsigned char *&left, const unsigned char *&right) {
        if (left)
            return;
        fixture.window(std::llround(now * AudioSource::sampleRate), l, r);
        left = l;
        right = r;
    }
};

void md_listen(double now, const unsigned char *left, const unsigned char *right) {
    Window fallback(now, left, right);
    md3_set_clock(now);
    g_plugin.PluginListen(const_cast<unsigned char *>(left), const_cast<unsigned char *>(right));
    g_plugin.DoCustomSoundAnalysis();
    for (int i = 0; i < 3; i++)
        levels[i] = g_plugin.mysound.imm_rel[i];
}

int md_frame(void *gpu, double now, const unsigned char *left, const unsigned char *right) {
    bridge_set_context(gpu);
    Window fallback(now, left, right);
    md3_set_clock(now);
    if (!g_plugin.PluginRender(const_cast<unsigned char *>(left), const_cast<unsigned char *>(right)))
        return 70;
    for (int i = 0; i < 3; i++)
        levels[i] = g_plugin.mysound.imm_rel[i];
    return reportErrors() ? 65 : 0;
}

int md_loading() {
    struct Loading : CPlugin {
        static int of(CPlugin &p) { return p.*(&Loading::m_nLoadingPreset); }
    };
    return Loading::of(g_plugin) != 0;
}

int md_resize(void *gpu, int width, int height) {
    if (md_loading())
        return 75;
    bridge_set_context(gpu);
    struct Resize : CPlugin {
        static void release(CPlugin &p) { (p.*(&Resize::CleanUpMyDX9Stuff))(0); }
        static int allocate(CPlugin &p) { return (p.*(&Resize::AllocateMyDX9Stuff))(); }
    };
    for (int i = 0; i < 16; i++)
        device->SetTexture(i, nullptr);
    Resize::release(g_plugin);
    pp.BackBufferWidth = width;
    pp.BackBufferHeight = height;
    device->Reset(&pp);
    if (!md2_resize_host(&pp) || !Resize::allocate(g_plugin)) {
        reportErrors();
        return 70;
    }
    reportErrors();
    return 0;
}

unsigned md_abandoned() {
    return compiler_abandoned();
}

uint32_t md_backbuffer(void *gpu) {
    bridge_set_context(gpu);
    return bridge_backbuffer(device);
}

const float *md_levels() {
    return levels;
}

void md_sound(float *wave, float *spectrum) {
    struct Sound : CPlugin {
        static const td_soundinfo &of(CPlugin &p) { return p.*(&Sound::m_sound); }
    };
    const td_soundinfo &snd = Sound::of(g_plugin);
    memcpy(wave, snd.fWaveform[0], sizeof snd.fWaveform[0]);
    memcpy(spectrum, snd.fSpectrum[0], sizeof snd.fSpectrum[0]);
}

int md_warp(float *out, int capacity, int *width, int *height) {
    struct Mesh : CPlugin {
        static MYVERTEX *verts(CPlugin &p) { return p.*(&Mesh::m_verts); }
        static int gx(CPlugin &p) { return p.*(&Mesh::m_nGridX); }
        static int gy(CPlugin &p) { return p.*(&Mesh::m_nGridY); }
    };
    MYVERTEX *v = Mesh::verts(g_plugin);
    int w = Mesh::gx(g_plugin) + 1, h = Mesh::gy(g_plugin) + 1;
    *width = w;
    *height = h;
    if (!v || w * h * 2 > capacity)
        return 0;
    for (int i = 0; i < w * h; i++) {
        out[2 * i] = v[i].tu - v[i].tu_orig;
        out[2 * i + 1] = v[i].tv - v[i].tv_orig;
    }
    return w * h;
}

int md_window_size() {
    return AudioSource::windowSize;
}

int md_state(char *out, int size) {
    std::string s;
    char line[160];
    for (int i = 0; i < NUM_Q_VAR; i++) {
        std::snprintf(line, sizeof line, "q%d=%.17g\n", i + 1, *g_plugin.m_pState->var_pf_q[i]);
        s += line;
    }
    for (int i = 0; i < 3; i++) {
        std::snprintf(line, sizeof line, "imm%d=%.9g avg%d=%.9g\n", i, g_plugin.mysound.imm[i], i, g_plugin.mysound.avg[i]);
        s += line;
    }
    std::snprintf(line, sizeof line, "rand_frame=%.9g,%.9g,%.9g,%.9g time=%.9g\n", g_plugin.m_rand_frame.x, g_plugin.m_rand_frame.y, g_plugin.m_rand_frame.z,
                  g_plugin.m_rand_frame.w, g_plugin.GetTime());
    s += line;
    if (out && size > 0)
        std::snprintf(out, size_t(size), "%s", s.c_str());
    return int(s.size());
}
}
