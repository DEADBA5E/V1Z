#include "audio.h"
#include "md2host.h"
#include "plugin.h"
#include "record.h"
#include "runtime.h"

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <string>
#include <sys/stat.h>
#include <vector>

#ifdef WEB_WEBGPU
#include "webgpu.h"
#endif

CPlugin g_plugin;
HINSTANCE api_orig_hinstance = nullptr;
_locale_t g_use_C_locale = nullptr;
char keyMappings[8];

static std::string shaderDumpDir;

extern "C" HRESULT WINAPI d3dx_compile_shader(const char *source, UINT length, const D3DXMACRO *defines, ID3DXInclude *include, const char *entry, const char *profile,
                                   DWORD flags, ID3DXBuffer **shader, ID3DXBuffer **errors, ID3DXConstantTable **table);

static uint64_t fnv(const void *data, size_t size) {
    uint64_t h = 1469598103934665603ull;
    for (size_t i = 0; i < size; i++)
        h = (h ^ static_cast<const uint8_t *>(data)[i]) * 1099511628211ull;
    return h;
}

HRESULT WINAPI D3DXCompileShader(const char *source, UINT length, const D3DXMACRO *defines, ID3DXInclude *include, const char *entry, const char *profile,
                                 DWORD flags, ID3DXBuffer **shader, ID3DXBuffer **errors, ID3DXConstantTable **table) {
    HRESULT hr = d3dx_compile_shader(source, length, defines, include, entry, profile, flags, shader, errors, table);
    d3d9_note("compile", std::string(entry) + " " + profile + (FAILED(hr) ? " failed" : " ok"));
    if (!shaderDumpDir.empty()) {
        char name[64];
        snprintf(name, sizeof name, "%016llx", static_cast<unsigned long long>(fnv(source, length)));
        std::string base = shaderDumpDir + "/" + name;
        if (FILE *f = fopen((base + ".hlsl").c_str(), "wb")) {
            fprintf(f, "// entry=%s profile=%s\n", entry, profile);
            fwrite(source, 1, length, f);
            fclose(f);
        }
        if (SUCCEEDED(hr) && shader && *shader)
            if (FILE *f = fopen((base + ".d3dbc").c_str(), "wb")) {
                fwrite((*shader)->GetBufferPointer(), 1, (*shader)->GetBufferSize(), f);
                fclose(f);
            }
        if (FAILED(hr) && errors && *errors)
            if (FILE *f = fopen((base + ".err").c_str(), "wb")) {
                fputs(static_cast<const char *>((*errors)->GetBufferPointer()), f);
                fclose(f);
            }
    }
    return hr;
}

struct Options {
    std::string preset;
    std::string audio = "pulse";
    std::string root;
    std::string inventory;
    std::string out;
    int frames = 120;
    int width = 640;
    int height = 360;
    double fps = 60;
    unsigned seed = 1;
    bool lenient = false;
    bool printState = false;
};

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
        else if (flag == "-audio")
            o.audio = value;
        else if (flag == "-root")
            o.root = value;
        else if (flag == "-inventory")
            o.inventory = value;
        else if (flag == "-dump-shaders")
            shaderDumpDir = value;
        else if (flag == "-out")
            o.out = value;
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
    return !o.preset.empty() && !o.root.empty() && o.frames > 0 && o.width >= 16 && o.height >= 16 && o.fps > 0;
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

static std::wstring directoryOf(const std::wstring &path) {
    size_t slash = path.find_last_of(L"/\\");
    return slash == std::wstring::npos ? std::wstring(L".\\") : path.substr(0, slash + 1);
}

static void printState() {
    for (int i = 0; i < NUM_Q_VAR; i++)
        std::printf("q%d=%.17g\n", i + 1, *g_plugin.m_pState->var_pf_q[i]);
    for (int i = 0; i < 3; i++)
        std::printf("imm%d=%.9g avg%d=%.9g\n", i, g_plugin.mysound.imm[i], i, g_plugin.mysound.avg[i]);
    std::printf("rand_frame=%.9g,%.9g,%.9g,%.9g time=%.9g\n", g_plugin.m_rand_frame.x, g_plugin.m_rand_frame.y, g_plugin.m_rand_frame.z,
                g_plugin.m_rand_frame.w, g_plugin.GetTime());
}

static int reportErrors(bool lenient) {
    int failures = 0;
    for (const ErrorMsg &e : g_plugin.m_errors) {
        bool fatal = e.category == ERR_PRESET && !lenient;
        std::fprintf(stderr, "md2-web: %s: %s\n", fatal ? "error" : "warning", narrow(e.msg.c_str()).c_str());
        failures += fatal;
    }
    g_plugin.ClearErrors();
    return failures;
}

static Backend *makeBackend(const Options &o) {
#ifdef WEB_WEBGPU
    return webgpu_backend(!o.inventory.empty());
#else
    return new Recorder;
#endif
}

int main(int argc, char **argv) {
    Options o;
    if (!parse(argc, argv, o)) {
        std::fputs("usage: md2-web -preset FILE.milk -root DIR [-frames 120] [-size 640x360] [-seed 1] [-audio pulse] [-print-state] "
                   "[-inventory FILE.json] [-dump-shaders DIR] [-out frame.png]\n",
                   stderr);
        return 64;
    }

    AudioSource audio;
    std::string audioError;
    if (!audio.open(o.audio, audioError)) {
        std::fprintf(stderr, "md2-web: %s\n", audioError.c_str());
        return 66;
    }

    std::wstring preset = milkdropPath(widen(o.preset));
    std::wstring root = milkdropPath(widen(o.root));
    if (root.back() != L'\\')
        root += L'\\';

    D3DPRESENT_PARAMETERS pp = {};
    pp.BackBufferWidth = o.width;
    pp.BackBufferHeight = o.height;
    pp.BackBufferFormat = D3DFMT_X8R8G8B8;
    pp.BackBufferCount = 1;
    pp.SwapEffect = D3DSWAPEFFECT_COPY;
    pp.Windowed = TRUE;
    pp.EnableAutoDepthStencil = TRUE;
    pp.AutoDepthStencilFormat = D3DFMT_D24X8;
    pp.PresentationInterval = D3DPRESENT_INTERVAL_IMMEDIATE;

    Backend *backend = makeBackend(o);
    auto *d3d = new Direct3D(backend);
    IDirect3DDevice9 *device = nullptr;
    d3d->CreateDevice(D3DADAPTER_DEFAULT, D3DDEVTYPE_HAL, nullptr, 0, &pp, &device);

    srand(o.seed);
    md3_set_clock(0);
    g_plugin.PluginPreInitialize(nullptr, nullptr);
    g_plugin.m_fixed_frame_time = static_cast<float>(1.0 / o.fps);
    g_plugin.m_bInitialPresetSelected = true;
    g_plugin.m_bSongTitleAnims = false;
    g_plugin.m_bHardCutsDisabled = true;
    g_plugin.m_fTimeBetweenPresets = 1e6f;
    g_plugin.m_fTimeBetweenPresetsRand = 0;
    g_plugin.m_fTimeBetweenRandomSongTitles = -1;
    g_plugin.m_fTimeBetweenRandomCustomMsgs = -1;
    g_plugin.m_bPreventScollLockHandling = true;
    lstrcpynW(g_plugin.m_szMilkdrop2Path, root.c_str(), MAX_PATH);
    lstrcpynW(g_plugin.m_szPresetDir, directoryOf(preset).c_str(), MAX_PATH);

    int status = 0;
    md2_set_host_device(device, &pp, nullptr);
    if (!g_plugin.PluginInitialize()) {
        std::fprintf(stderr, "md2-web: MilkDrop failed to initialize\n");
        reportErrors(true);
        status = 70;
    } else {
        reportErrors(true);
        g_plugin.LoadPreset(preset.c_str(), 0.0f);
        if (reportErrors(o.lenient)) {
            std::fprintf(stderr, "md2-web: preset failed to load: %s\n", o.preset.c_str());
            status = 65;
        }
    }

    unsigned char left[AudioSource::windowSize], right[AudioSource::windowSize];
    for (int frame = 0; !status && frame < o.frames; frame++) {
        double now = (frame + 1) / o.fps;
        md3_set_clock(now);
        audio.window(std::llround(now * AudioSource::sampleRate), left, right);
        if (!g_plugin.PluginRender(left, right)) {
            std::fprintf(stderr, "md2-web: render failed at frame %d\n", frame);
            status = 70;
        }
    }

    if (!status && o.printState)
        printState();
#ifdef WEB_WEBGPU
    if (!status && !o.out.empty())
        webgpu_write_frame(static_cast<Device *>(device), o.out.c_str());
#endif
    if (!o.inventory.empty() && !d3d9_write_notes(o.inventory))
        std::fprintf(stderr, "md2-web: could not write %s\n", o.inventory.c_str());
    return status;
}
