#include "audio.h"

#define GL_SILENCE_DEPRECATION 1
#include <SDL3/SDL.h>
#include <SDL3/SDL_opengl.h>
#include <projectM-4/projectM.h>

#define STB_IMAGE_WRITE_IMPLEMENTATION
#include "stb_image_write.h"

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <filesystem>
#include <string>
#include <vector>

extern "C" void projectm_v1z_seed(uint32_t seed);
extern "C" const double *projectm_v1z_frame_state(int *count);

#define ENGINE "pm-render"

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
    "                 [-seed 1] [-audio silence|sine|pulse|FILE.s16] [-root DIR] [-lenient] [-print-state]\n"
    "\n"
    "Renders FILE.milk with projectM offline at a fixed timestep and writes the last frame as PNG.\n"
    "-root is the texture directory (default: textures next to the executable).\n"
    "-audio FILE reads raw signed 16-bit little-endian stereo PCM at 48 kHz.\n"
    "-lenient renders even when projectM reports preset problems (bad code, shader or texture).\n"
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

static std::string defaultRoot() {
    const char *base = SDL_GetBasePath();
    return std::string(base ? base : "") + "textures";
}

struct GL {
    PFNGLGENFRAMEBUFFERSPROC genFramebuffers;
    PFNGLBINDFRAMEBUFFERPROC bindFramebuffer;
    PFNGLDELETEFRAMEBUFFERSPROC deleteFramebuffers;
    PFNGLGENRENDERBUFFERSPROC genRenderbuffers;
    PFNGLBINDRENDERBUFFERPROC bindRenderbuffer;
    PFNGLRENDERBUFFERSTORAGEPROC renderbufferStorage;
    PFNGLDELETERENDERBUFFERSPROC deleteRenderbuffers;
    PFNGLFRAMEBUFFERRENDERBUFFERPROC framebufferRenderbuffer;
    PFNGLCHECKFRAMEBUFFERSTATUSPROC checkFramebufferStatus;
    void(APIENTRY *readPixels)(GLint, GLint, GLsizei, GLsizei, GLenum, GLenum, void *);
    void(APIENTRY *pixelStorei)(GLenum, GLint);
    void(APIENTRY *finish)();
    const GLubyte *(APIENTRY *getString)(GLenum);

    template <typename T> static bool load(T &fn, const char *name) {
        fn = reinterpret_cast<T>(SDL_GL_GetProcAddress(name));
        return fn != nullptr;
    }

    bool load() {
        return load(genFramebuffers, "glGenFramebuffers") && load(bindFramebuffer, "glBindFramebuffer") &&
               load(deleteFramebuffers, "glDeleteFramebuffers") && load(genRenderbuffers, "glGenRenderbuffers") &&
               load(bindRenderbuffer, "glBindRenderbuffer") && load(renderbufferStorage, "glRenderbufferStorage") &&
               load(deleteRenderbuffers, "glDeleteRenderbuffers") && load(framebufferRenderbuffer, "glFramebufferRenderbuffer") &&
               load(checkFramebufferStatus, "glCheckFramebufferStatus") && load(readPixels, "glReadPixels") &&
               load(pixelStorei, "glPixelStorei") && load(finish, "glFinish") && load(getString, "glGetString");
    }
};

class Context {
public:
    bool create(int width, int height) {
#ifdef __linux__
        if (!std::getenv("SDL_VIDEO_DRIVER"))
            SDL_SetHint(SDL_HINT_VIDEO_DRIVER, "offscreen,x11,wayland");
#endif
        if (!SDL_Init(SDL_INIT_VIDEO)) {
            std::fprintf(stderr, ENGINE ": SDL_Init: %s\n", SDL_GetError());
            return false;
        }
        SDL_GL_SetAttribute(SDL_GL_CONTEXT_MAJOR_VERSION, 3);
        SDL_GL_SetAttribute(SDL_GL_CONTEXT_MINOR_VERSION, 3);
        SDL_GL_SetAttribute(SDL_GL_CONTEXT_PROFILE_MASK, SDL_GL_CONTEXT_PROFILE_CORE);
#ifdef __APPLE__
        SDL_GL_SetAttribute(SDL_GL_CONTEXT_FLAGS, SDL_GL_CONTEXT_FORWARD_COMPATIBLE_FLAG);
#endif
        window = SDL_CreateWindow(ENGINE, width, height, SDL_WINDOW_OPENGL | SDL_WINDOW_HIDDEN);
        if (!window) {
            std::fprintf(stderr, ENGINE ": SDL_CreateWindow: %s\n", SDL_GetError());
            return false;
        }
        context = SDL_GL_CreateContext(window);
        if (!context || !SDL_GL_MakeCurrent(window, context)) {
            std::fprintf(stderr, ENGINE ": SDL_GL_CreateContext: %s\n", SDL_GetError());
            return false;
        }
        if (!gl.load()) {
            std::fprintf(stderr, ENGINE ": OpenGL 3.3 functions missing\n");
            return false;
        }
        gl.genRenderbuffers(1, &color);
        gl.bindRenderbuffer(GL_RENDERBUFFER, color);
        gl.renderbufferStorage(GL_RENDERBUFFER, GL_RGBA8, width, height);
        gl.genFramebuffers(1, &framebuffer);
        gl.bindFramebuffer(GL_FRAMEBUFFER, framebuffer);
        gl.framebufferRenderbuffer(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_RENDERBUFFER, color);
        if (gl.checkFramebufferStatus(GL_FRAMEBUFFER) != GL_FRAMEBUFFER_COMPLETE) {
            std::fprintf(stderr, ENGINE ": framebuffer incomplete\n");
            return false;
        }
        gl.bindFramebuffer(GL_FRAMEBUFFER, 0);
        return true;
    }

    ~Context() {
        if (framebuffer)
            gl.deleteFramebuffers(1, &framebuffer);
        if (color)
            gl.deleteRenderbuffers(1, &color);
        if (context)
            SDL_GL_DestroyContext(context);
        if (window)
            SDL_DestroyWindow(window);
        SDL_Quit();
    }

    std::string renderer() const {
        const char *driver = SDL_GetCurrentVideoDriver();
        return std::string(reinterpret_cast<const char *>(gl.getString(GL_RENDERER))) + ", GL " +
               reinterpret_cast<const char *>(gl.getString(GL_VERSION)) + ", SDL " + (driver ? driver : "?");
    }

    bool writePng(const std::string &path, int width, int height) const {
        std::vector<unsigned char> rgba(size_t(width) * height * 4), rgb(size_t(width) * height * 3);
        gl.finish();
        gl.bindFramebuffer(GL_READ_FRAMEBUFFER, framebuffer);
        gl.pixelStorei(GL_PACK_ALIGNMENT, 1);
        gl.readPixels(0, 0, width, height, GL_RGBA, GL_UNSIGNED_BYTE, rgba.data());
        for (int y = 0; y < height; y++)
            for (int x = 0; x < width; x++)
                for (int c = 0; c < 3; c++)
                    rgb[(size_t(y) * width + x) * 3 + c] = rgba[(size_t(height - 1 - y) * width + x) * 4 + c];
        return stbi_write_png(path.c_str(), width, height, 3, rgb.data(), width * 3) != 0;
    }

    GLuint framebuffer = 0;

private:
    SDL_Window *window = nullptr;
    SDL_GLContext context = nullptr;
    GLuint color = 0;
    GL gl{};
};

struct Problem {
    std::string message;
    bool presetError;
};

struct Problems {
    std::vector<Problem> list;
    bool loadFailed = false;
};

static void onLog(const char *message, projectm_log_level level, void *data) {
    if (level >= PROJECTM_LOG_LEVEL_WARN)
        static_cast<Problems *>(data)->list.push_back({message, std::strstr(message, "[TextureManager]") == nullptr});
}

static void onPresetFailed(const char *, const char *message, void *data) {
    auto *problems = static_cast<Problems *>(data);
    problems->loadFailed = true;
    problems->list.push_back({message, true});
}

static int report(Problems &problems, bool lenient) {
    int failures = 0;
    std::vector<std::string> seen;
    for (const Problem &p : problems.list) {
        bool fatal = p.presetError && !lenient;
        failures += fatal;
        if (std::find(seen.begin(), seen.end(), p.message) != seen.end())
            continue;
        seen.push_back(p.message);
        std::fprintf(stderr, ENGINE ": %s: %s\n", fatal ? "error" : "warning", p.message.c_str());
    }
    problems.list.clear();
    return failures;
}

static void printState(projectm_handle pm) {
    int count = 0;
    const double *state = projectm_v1z_frame_state(&count);
    for (int i = 0; i < 32; i++)
        std::printf("q%d=%.17g\n", i + 1, state[i]);
    std::printf("bass=%.9g mid=%.9g treb=%.9g\n", state[32], state[33], state[34]);
    std::printf("bass_att=%.9g mid_att=%.9g treb_att=%.9g\n", state[35], state[36], state[37]);
    std::printf("frame=%.9g progress=%.9g time=%.9g\n", state[40], state[39], projectm_get_last_frame_time(pm));
}

static void configure(projectm_handle pm, const Options &o, const std::string &root) {
    projectm_set_window_size(pm, o.width, o.height);
    projectm_set_mesh_size(pm, 64, 48);
    projectm_set_fps(pm, static_cast<int32_t>(std::lround(o.fps)));
    projectm_set_aspect_correction(pm, true);
    projectm_set_preset_locked(pm, true);
    projectm_set_preset_duration(pm, 1.0e6);
    projectm_set_easter_egg(pm, 0);
    projectm_set_hard_cut_enabled(pm, false);
    projectm_set_preset_start_clean(pm, true);
    projectm_set_frame_time(pm, 0);
    if (!root.empty()) {
        const char *paths[] = {root.c_str()};
        projectm_set_texture_search_paths(pm, paths, 1);
    }
}

int main(int argc, char **argv) {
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
    std::error_code ec;
    if (!std::filesystem::is_regular_file(o.preset, ec)) {
        std::fprintf(stderr, ENGINE ": preset not found: %s\n", o.preset.c_str());
        return 66;
    }
    if (!o.root.empty() && !std::filesystem::is_directory(o.root, ec)) {
        std::fprintf(stderr, ENGINE ": texture directory not found: %s\n", o.root.c_str());
        return 66;
    }

    Context context;
    if (!context.create(o.width, o.height))
        return 70;
    std::string root = o.root;
    if (root.empty() && std::filesystem::is_directory(defaultRoot(), ec))
        root = defaultRoot();
    if (std::getenv("PM_RENDER_VERBOSE"))
        std::fprintf(stderr, ENGINE ": %s\n", context.renderer().c_str());

    Problems problems;
    projectm_set_log_level(PROJECTM_LOG_LEVEL_WARN, false);
    projectm_set_log_callback(onLog, false, &problems);
    projectm_v1z_seed(o.seed);
    projectm_handle pm = projectm_create_with_opengl_load_proc([](const char *name, void *) -> void * { return reinterpret_cast<void *>(SDL_GL_GetProcAddress(name)); }, nullptr);
    if (!pm) {
        std::fprintf(stderr, ENGINE ": projectM failed to initialize\n");
        report(problems, true);
        return 70;
    }
    report(problems, true);
    projectm_set_preset_switch_failed_event_callback(pm, onPresetFailed, &problems);
    configure(pm, o, root);

    int status = 0;
    projectm_load_preset_file(pm, o.preset.c_str(), false);
    if (problems.loadFailed) {
        report(problems, false);
        std::fprintf(stderr, ENGINE ": preset failed to load: %s\n", o.preset.c_str());
        status = 65;
    }
    std::vector<float> pcm;
    const unsigned maxSamples = projectm_pcm_get_max_samples();
    for (int frame = 0; !status && frame < o.frames; frame++) {
        int64_t begin = std::llround(frame * AudioSource::sampleRate / o.fps);
        int64_t end = std::llround((frame + 1) * AudioSource::sampleRate / o.fps);
        for (int64_t at = begin; at < end;) {
            int count = static_cast<int>(std::min<int64_t>(end - at, maxSamples));
            pcm.resize(size_t(count) * 2);
            audio.samples(at, count, pcm.data());
            projectm_pcm_add_float(pm, pcm.data(), count, PROJECTM_STEREO);
            at += count;
        }
        projectm_set_frame_time(pm, (frame + 1) / o.fps);
        projectm_opengl_render_frame_fbo(pm, context.framebuffer);
        if (frame == 0 && report(problems, o.lenient)) {
            std::fprintf(stderr, ENGINE ": preset failed to load: %s\n", o.preset.c_str());
            status = 65;
        }
    }
    report(problems, true);

    if (!status && o.printState)
        printState(pm);
    if (!status && !context.writePng(o.out, o.width, o.height)) {
        std::fprintf(stderr, ENGINE ": could not write %s\n", o.out.c_str());
        status = 73;
    }

    projectm_destroy(pm);
    return status;
}
