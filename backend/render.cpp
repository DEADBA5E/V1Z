//go:build projectm

// V1Z renderer: projectM fullscreen with a now-playing card and a steady REC
// indicator composited on top. See render.h for the threading contract.
#include "render.h"

#ifdef __APPLE__
#define GL_SILENCE_DEPRECATION 1
#include <OpenGL/gl3.h>
#else
#define GL_GLEXT_PROTOTYPES 1
#include <GL/gl.h>
#include <GL/glext.h>
#endif
#include <SDL2/SDL.h>
#include <SDL2/SDL_image.h>
#include <SDL2/SDL_ttf.h>
#include <projectM-4/projectM.h>

#include <algorithm>
#include <array>
#include <atomic>
#include <cctype>
#include <chrono>
#include <cmath>
#include <cstdio>
#include <ctime>
#include <map>
#include <mutex>
#include <optional>
#include <string>
#include <vector>

extern "C" void projectm_v1z_set_warp_callback(void (*callback)(int, int, int));

namespace {

std::atomic<bool> running{false};
std::atomic<bool> stopped{false};
std::atomic<double> fps{0};
v1z_preset_cb presetCallback = nullptr;
v1z_frame_cb frameCallback = nullptr;
struct FrameUpdate {
    std::vector<unsigned char> pixels;
    int width, height;
    bool first;
    std::vector<float> uv;
    int warpWidth = 0, warpHeight = 0, repeat = 0;
};

constexpr int warpWidth = 32, warpHeight = 24;
GLuint warpCaptureFbo = 0, warpCaptureTexture = 0;
std::vector<float> currentWarp;
int currentRepeat = 0;

void captureWarp(int width, int height, int repeat) {
    GLint readFbo, drawFbo, readBuffer;
    glGetIntegerv(GL_READ_FRAMEBUFFER_BINDING, &readFbo);
    glGetIntegerv(GL_DRAW_FRAMEBUFFER_BINDING, &drawFbo);
    glGetIntegerv(GL_READ_BUFFER, &readBuffer);
    glReadBuffer(GL_COLOR_ATTACHMENT1);
    glBindFramebuffer(GL_DRAW_FRAMEBUFFER, warpCaptureFbo);
    glBlitFramebuffer(0, 0, width, height, 0, 0, warpWidth, warpHeight, GL_COLOR_BUFFER_BIT, GL_LINEAR);
    glBindFramebuffer(GL_READ_FRAMEBUFFER, warpCaptureFbo);
    glReadBuffer(GL_COLOR_ATTACHMENT0);
    std::vector<float> pixels(warpWidth * warpHeight * 2);
    glReadPixels(0, 0, warpWidth, warpHeight, GL_RG, GL_FLOAT, pixels.data());
    currentWarp.resize(pixels.size());
    for (int y = 0; y < warpHeight; y++) {
        std::copy_n(pixels.data() + (warpHeight - y - 1) * warpWidth * 2, warpWidth * 2, currentWarp.data() + y * warpWidth * 2);
    }
    if (!std::all_of(currentWarp.begin(), currentWarp.end(), [](float v) { return std::isfinite(v); })) currentWarp.clear();
    currentRepeat = repeat;
    glBindFramebuffer(GL_READ_FRAMEBUFFER, readFbo);
    glReadBuffer(readBuffer);
    glBindFramebuffer(GL_DRAW_FRAMEBUFFER, drawFbo);
}

struct TrackUpdate {
    std::vector<unsigned char> jpeg;
    std::string title;
    std::string artist;
};

struct QrUpdate {
    std::vector<unsigned char> modules;
    int size = 0;
    std::string label;
};

// Artwork layer controls; effect 0 off, 1 vinyl, 2 VHS, 3 DVD, 4 pixel, 5 ASCII.
struct ArtworkLook {
    double opacity = 0, scale = .5, warp = .6, key = 0, screen = .35;
    int effect = 0;
};

struct Shared {
    std::mutex lock;
    std::optional<FrameUpdate> frame;
    std::optional<std::string> preset;
    std::vector<float> pcm;
    std::optional<TrackUpdate> track;
    std::optional<std::string> detail;
    std::optional<QrUpdate> qr;
    bool qrVisible = true;
    double transition = 2.0;
    double beatSensitivity = 1.0;
    bool blackout = false;
    bool hud = true;
    bool recording = false;
    double recordingStarted = 0;
    int snapshotW = 0, snapshotH = 0;  // requested size, 0 = none
    std::vector<unsigned char> snapshot;
    int snapshotReadyW = 0, snapshotReadyH = 0;
    double grade = 0.72;
    int gradeMode = 0;
    float palette[27] = {0};
    bool paletteActive = false;
    ArtworkLook artwork;
} shared;

const size_t kMaxQueuedFrames = 16384;

double now() {
    using namespace std::chrono;
    return duration<double>(steady_clock::now().time_since_epoch()).count();
}

GLuint compile(GLenum type, const char *source) {
    GLuint shader = glCreateShader(type);
    glShaderSource(shader, 1, &source, nullptr);
    glCompileShader(shader);
    GLint ok = GL_FALSE;
    glGetShaderiv(shader, GL_COMPILE_STATUS, &ok);
    if (!ok) {
        char log[1024] = {0};
        glGetShaderInfoLog(shader, sizeof(log), nullptr, log);
        std::fprintf(stderr, "render: shader compile failed: %s\n", log);
    }
    return shader;
}

// Rounded rectangles, soft shadows and textured quads in window pixels.
const char *kVertex = R"(#version 330 core
uniform vec2 uViewport;
uniform vec4 uRect;
uniform vec2 uUV;
out vec2 vUV;
out vec2 vLocal;
void main() {
  vec2 c = vec2((gl_VertexID & 1) != 0 ? 1.0 : 0.0, (gl_VertexID & 2) != 0 ? 1.0 : 0.0);
  vec2 p = uRect.xy + c * uRect.zw;
  vUV = c * uUV;
  vLocal = (c - 0.5) * uRect.zw;
  gl_Position = vec4(p.x / uViewport.x * 2.0 - 1.0, 1.0 - p.y / uViewport.y * 2.0, 0.0, 1.0);
}
)";

const char *kFragment = R"(#version 330 core
uniform vec4 uColor;
uniform vec2 uHalf;
uniform float uRadius;
uniform float uSoft;
uniform int uUseTexture;
uniform sampler2D uTexture;
in vec2 vUV;
in vec2 vLocal;
out vec4 color;
float box(vec2 p, vec2 b, float r) {
  vec2 q = abs(p) - b + r;
  return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}
void main() {
  float d = box(vLocal, uHalf, uRadius);
  float a = 1.0 - smoothstep(-uSoft, uSoft, d);
  vec4 c = uColor;
  if (uUseTexture == 1) c *= texture(uTexture, vUV);
  color = vec4(c.rgb, c.a * a);
}
)";

struct Texture {
    GLuint id = 0;
    int width = 0;
    int height = 0;

    void release() {
        if (id != 0) glDeleteTextures(1, &id);
        id = 0;
        width = height = 0;
    }

    // Takes ownership of nothing; converts to RGBA and uploads.
    bool upload(SDL_Surface *surface) {
        if (surface == nullptr) return false;
        SDL_Surface *rgba = SDL_ConvertSurfaceFormat(surface, SDL_PIXELFORMAT_ABGR8888, 0);
        if (rgba == nullptr) return false;
        if (id == 0) glGenTextures(1, &id);
        glBindTexture(GL_TEXTURE_2D, id);
        glPixelStorei(GL_UNPACK_ROW_LENGTH, rgba->pitch / 4);
        glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA8, rgba->w, rgba->h, 0, GL_RGBA, GL_UNSIGNED_BYTE, rgba->pixels);
        glPixelStorei(GL_UNPACK_ROW_LENGTH, 0);
        glGenerateMipmap(GL_TEXTURE_2D);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR_MIPMAP_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
        width = rgba->w;
        height = rgba->h;
        SDL_FreeSurface(rgba);
        return true;
    }
};

class Overlay {
public:
    bool init(const v1z_config &config, int height) {
        program_ = glCreateProgram();
        GLuint vs = compile(GL_VERTEX_SHADER, kVertex);
        GLuint fs = compile(GL_FRAGMENT_SHADER, kFragment);
        glAttachShader(program_, vs);
        glAttachShader(program_, fs);
        glLinkProgram(program_);
        glDeleteShader(vs);
        glDeleteShader(fs);
        glGenVertexArrays(1, &vao_);
        scale_ = height / 2160.0f;
        auto open = [&](const char *path, float size) -> TTF_Font * {
            if (path == nullptr || *path == 0) return nullptr;
            TTF_Font *font = TTF_OpenFont(path, std::max(8, (int)std::lround(size * scale_)));
            if (font == nullptr) std::fprintf(stderr, "render: font %s: %s\n", path, TTF_GetError());
            return font;
        };
        titleFont_ = open(config.font_bold, 76);
        artistFont_ = open(config.font_regular, 54);
        detailFont_ = open(config.font_regular, 38);
        recFont_ = open(config.font_bold, 40);
        qrFont_ = open(config.font_bold, 34);
        return true;
    }

    void shutdown() {
        art_.release();
        title_.release();
        artist_.release();
        detail_.release();
        rec_.release();
        qr_.release();
        qrLabel_.release();
        for (TTF_Font *f : {titleFont_, artistFont_, detailFont_, recFont_, qrFont_}) {
            if (f) TTF_CloseFont(f);
        }
        if (program_) glDeleteProgram(program_);
        if (vao_) glDeleteVertexArrays(1, &vao_);
    }

    void setTrack(const TrackUpdate &track) {
        // Fade the old card out before swapping in the new one.
        pending_ = track;
        if (cardAlpha_ <= 0.01f) applyPending();
    }

    void setQr(const QrUpdate &qr) {
        qr_.release();
        text(qrLabel_, qrFont_, qr.label);
        if (qr.size <= 0 || (int)qr.modules.size() < qr.size * qr.size) return;
        const int quiet = 3;
        const int side = qr.size + quiet * 2;
        std::vector<unsigned char> rgba((size_t)side * side * 4, 255);
        for (int y = 0; y < qr.size; ++y) {
            for (int x = 0; x < qr.size; ++x) {
                if (qr.modules[(size_t)y * qr.size + x] == 0) continue;
                unsigned char *px = &rgba[((size_t)(y + quiet) * side + x + quiet) * 4];
                px[0] = px[1] = px[2] = 0;
            }
        }
        glGenTextures(1, &qr_.id);
        glBindTexture(GL_TEXTURE_2D, qr_.id);
        glPixelStorei(GL_UNPACK_ALIGNMENT, 1);
        glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA8, side, side, 0, GL_RGBA, GL_UNSIGNED_BYTE, rgba.data());
        glPixelStorei(GL_UNPACK_ALIGNMENT, 4);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_NEAREST);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
        qr_.width = qr_.height = side;
    }

    void setDetail(const std::string &detail) {
        if (detail == detailText_) return;
        detailText_ = detail;
        text(detail_, detailFont_, detail);
    }

    void draw(int width, int height, double dt, bool hud, bool recording, double recordingStarted, bool qr,
              float blackout) {
        bool hasCard = !titleText_.empty() || art_.id != 0;
        float target = (hud && hasCard && !pending_) ? 1.0f : 0.0f;
        float step = (float)(dt / 0.6);
        cardAlpha_ = target > cardAlpha_ ? std::min(target, cardAlpha_ + step) : std::max(target, cardAlpha_ - step);
        if (pending_ && cardAlpha_ <= 0.01f) applyPending();

        glEnable(GL_BLEND);
        glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
        glUseProgram(program_);
        glUniform2f(glGetUniformLocation(program_, "uViewport"), (float)width, (float)height);
        glBindVertexArray(vao_);

        if (cardAlpha_ > 0.001f) drawCard(height, cardAlpha_);
        if (hud && recording) drawRecording(width, recordingStarted);
        if (hud && qr && qr_.id != 0) drawQr();
        if (blackout > 0.001f) {
            rect(0, 0, (float)width, (float)height, 0, 0.5f, 0, 0, 0, blackout);
        }

        glBindVertexArray(0);
        glDisable(GL_BLEND);
    }

private:
    void applyPending() {
        if (!pending_) return;
        TrackUpdate track = std::move(*pending_);
        pending_.reset();
        art_.release();
        if (!track.jpeg.empty()) {
            SDL_RWops *rw = SDL_RWFromConstMem(track.jpeg.data(), (int)track.jpeg.size());
            SDL_Surface *image = IMG_Load_RW(rw, 1);
            if (image == nullptr) {
                std::fprintf(stderr, "render: artwork decode failed: %s\n", IMG_GetError());
            } else {
                art_.upload(image);
                SDL_FreeSurface(image);
            }
        }
        titleText_ = track.title;
        text(title_, titleFont_, track.title);
        text(artist_, artistFont_, track.artist);
    }

    void text(Texture &texture, TTF_Font *font, const std::string &value) {
        texture.release();
        if (font == nullptr || value.empty()) return;
        SDL_Surface *surface = TTF_RenderUTF8_Blended(font, value.c_str(), SDL_Color{255, 255, 255, 255});
        if (surface == nullptr) return;
        texture.upload(surface);
        SDL_FreeSurface(surface);
    }

    void rect(float x, float y, float w, float h, float radius, float soft, float r, float g, float b, float a,
              const Texture *texture = nullptr, float inset = 0, float uvx = 1) {
        // The quad is grown by `inset` so soft edges are not clipped.
        glUniform4f(glGetUniformLocation(program_, "uRect"), x - inset, y - inset, w + inset * 2, h + inset * 2);
        glUniform2f(glGetUniformLocation(program_, "uHalf"), w * 0.5f, h * 0.5f);
        glUniform1f(glGetUniformLocation(program_, "uRadius"), radius);
        glUniform1f(glGetUniformLocation(program_, "uSoft"), soft);
        glUniform4f(glGetUniformLocation(program_, "uColor"), r, g, b, a);
        glUniform1i(glGetUniformLocation(program_, "uUseTexture"), texture ? 1 : 0);
        glUniform2f(glGetUniformLocation(program_, "uUV"), uvx, 1.0f);
        if (texture) {
            glActiveTexture(GL_TEXTURE0);
            glBindTexture(GL_TEXTURE_2D, texture->id);
            glUniform1i(glGetUniformLocation(program_, "uTexture"), 0);
        }
        glDrawArrays(GL_TRIANGLE_STRIP, 0, 4);
    }

    void drawCard(int height, float alpha) {
        const float s = scale_;
        const float margin = 110 * s;
        const float artSize = 400 * s;
        const float pad = 34 * s;
        const float gap = 48 * s;
        float textWidth = (float)std::max({title_.width, artist_.width, detail_.width});
        float maxText = 1900 * s;
        textWidth = std::min(textWidth, maxText);
        bool hasArt = art_.id != 0;
        float artW = hasArt ? artSize : 0;
        float panelW = pad + artW + (hasArt && textWidth > 0 ? gap : 0) + textWidth + pad;
        float panelH = artSize + pad * 2;
        float panelX = margin;
        float panelY = height - margin - panelH;

        rect(panelX, panelY + 14 * s, panelW, panelH, 40 * s, 40 * s, 0, 0, 0, 0.45f * alpha, nullptr, 60 * s);
        rect(panelX, panelY, panelW, panelH, 40 * s, 1.0f, 0.03f, 0.03f, 0.04f, 0.62f * alpha);

        float x = panelX + pad;
        float y = panelY + pad;
        if (hasArt) {
            rect(x, y, artSize, artSize, 22 * s, 1.0f, 1, 1, 1, alpha, &art_);
            x += artSize + gap;
        }
        // Title, artist, detail stacked and vertically centred against the art.
        float lines = (float)(title_.height + artist_.height + detail_.height) + 18 * s;
        float ty = y + (artSize - lines) * 0.5f;
        auto line = [&](const Texture &t, float a) {
            if (t.id == 0) return;
            float w = std::min((float)t.width, maxText);
            // Long text is clipped rather than squeezed.
            rect(x, ty, w, (float)t.height, 0, 0.5f, 1, 1, 1, a * alpha, &t, 0, w / (float)t.width);
            ty += t.height + 9 * s;
        };
        line(title_, 1.0f);
        line(artist_, 0.85f);
        line(detail_, 0.6f);
    }

    void drawRecording(int width, double started) {
        const float s = scale_;
        long elapsed = started > 0 ? (long)std::max(0.0, (double)std::time(nullptr) - started) : 0;
        char label[32];
        std::snprintf(label, sizeof(label), "REC %02ld:%02ld:%02ld", elapsed / 3600, (elapsed / 60) % 60, elapsed % 60);
        if (recText_ != label) {
            recText_ = label;
            text(rec_, recFont_, label);
        }
        float dot = 26 * s;
        float pad = 22 * s;
        float w = pad + dot + 18 * s + rec_.width + pad;
        float h = std::max((float)rec_.height, dot) + pad * 1.4f;
        float x = width - 110 * s - w;
        float y = 100 * s;
        rect(x, y, w, h, h * 0.5f, 1.0f, 0.03f, 0.03f, 0.04f, 0.55f);
        rect(x + pad, y + (h - dot) * 0.5f, dot, dot, dot * 0.5f, 1.0f, 0.93f, 0.16f, 0.2f, 1.0f);
        rect(x + pad + dot + 18 * s, y + (h - rec_.height) * 0.5f, (float)rec_.width, (float)rec_.height, 0, 0.5f, 1, 1,
             1, 0.92f, &rec_);
    }

    void drawQr() {
        const float s = scale_;
        const float side = 300 * s;
        const float pad = 16 * s;
        const float x = 110 * s;
        const float y = 100 * s;
        float labelH = qrLabel_.id ? (float)qrLabel_.height + pad : 0;
        float panelW = std::max(side, (float)qrLabel_.width) + pad * 2;
        rect(x, y, panelW, side + labelH + pad * 2, 24 * s, 1.0f, 0.03f, 0.03f, 0.04f, 0.55f);
        rect(x + (panelW - side) * 0.5f, y + pad, side, side, 12 * s, 1.0f, 1, 1, 1, 1, &qr_);
        if (qrLabel_.id) {
            rect(x + (panelW - qrLabel_.width) * 0.5f, y + pad + side + pad * 0.6f, (float)qrLabel_.width,
                 (float)qrLabel_.height, 0, 0.5f, 1, 1, 1, 0.9f, &qrLabel_);
        }
    }

    GLuint program_ = 0;
    GLuint vao_ = 0;
    float scale_ = 1;
    TTF_Font *titleFont_ = nullptr;
    TTF_Font *artistFont_ = nullptr;
    TTF_Font *detailFont_ = nullptr;
    TTF_Font *recFont_ = nullptr;
    TTF_Font *qrFont_ = nullptr;
    Texture art_, title_, artist_, detail_, rec_, qr_, qrLabel_;
    std::string titleText_, detailText_, recText_;
    std::optional<TrackUpdate> pending_;
    float cardAlpha_ = 0;
};

// Artwork palette grading, ported from deadviz (src/visuals/image.cpp and
// shaders/artwork.frag), which in turn matches the DEADCA7 Mac renderer.
using Color = std::array<float, 3>;
using Palette = std::array<Color, 9>;

float colorDistance(Color a, Color b) {
    float d = 0;
    for (int i = 0; i < 3; ++i) d += (a[i] - b[i]) * (a[i] - b[i]);
    return std::sqrt(d);
}
float colorLuma(Color c) { return .2126f * c[0] + .7152f * c[1] + .0722f * c[2]; }

// Quantise to a 16-level RGB grid, rank bins by count weighted towards
// saturated mid-tones, then keep the nine most distinct means.
Palette extractPalette(const unsigned char *rgba, int width, int height, int pitch) {
    struct Candidate {
        Color sum{};
        double score = 0;
        int count = 0, key = 0;
    };
    std::map<int, Candidate> bins;
    int step = std::max(1, (int)std::sqrt((double)width * height / 50000));
    for (int y = 0; y < height; y += step) {
        for (int x = 0; x < width; x += step) {
            const unsigned char *px = rgba + (size_t)y * pitch + (size_t)x * 4;
            float alpha = px[3] / 255.f;
            if (alpha < 16 / 255.f) continue;
            Color c{px[0] / 255.f * alpha, px[1] / 255.f * alpha, px[2] / 255.f * alpha};
            float hi = std::max({c[0], c[1], c[2]}), lo = std::min({c[0], c[1], c[2]});
            float sat = hi <= .0001f ? 0 : (hi - lo) / hi;
            int key = ((int)std::round(c[0] * 15) << 8) | ((int)std::round(c[1] * 15) << 4) | (int)std::round(c[2] * 15);
            Candidate &b = bins[key];
            b.key = key;
            ++b.count;
            for (int k = 0; k < 3; ++k) b.sum[k] += c[k];
            b.score += .35 + sat * .45 + (1 - std::abs(colorLuma(c) - .5) * 1.2) * .20;
        }
    }
    std::vector<Candidate> ranked;
    for (auto &entry : bins) {
        Candidate b = entry.second;
        b.score *= b.count;
        ranked.push_back(b);
    }
    std::sort(ranked.begin(), ranked.end(), [](const Candidate &a, const Candidate &b) {
        if (a.score != b.score) return a.score > b.score;
        if (a.count != b.count) return a.count > b.count;
        return a.key < b.key;
    });
    std::vector<Color> chosen;
    for (const Candidate &b : ranked) {
        Color c{b.sum[0] / b.count, b.sum[1] / b.count, b.sum[2] / b.count};
        bool distinct = true;
        for (Color prior : chosen) {
            if (colorDistance(c, prior) <= .12f) distinct = false;
        }
        if (distinct) chosen.push_back(c);
        if (chosen.size() == 9) break;
    }
    Palette out{};
    for (int i = 0; i < 9; ++i) {
        out[i] = chosen.empty() ? Color{.18f + i * .02f, .18f + i * .02f, .18f + i * .02f} : chosen[i % chosen.size()];
    }
    return out;
}

const char *kGradeVertex = R"(#version 330 core
out vec2 vUV;
void main() {
  vec2 p = vec2((gl_VertexID & 1) != 0 ? 1.0 : -1.0, (gl_VertexID & 2) != 0 ? 1.0 : -1.0);
  vUV = p * 0.5 + 0.5;
  gl_Position = vec4(p, 0.0, 1.0);
}
)";

// Scene energy and its rise, from twelve scene samples, smoothed in a 1x1
// history texture (deadviz shaders/pulse.frag).
const char *kPulseFragment = R"(#version 330 core
uniform sampler2D uScene;
uniform sampler2D uHistory;
uniform ivec2 sceneSize;
uniform int initialized;
out vec4 color;
void main() {
  float total = 0.0, peak = 0.0;
  for (int y = 0; y < 3; ++y) for (int x = 0; x < 4; ++x) {
    ivec2 p = ivec2((2 * x + 1) * sceneSize.x / 8, (2 * y + 1) * sceneSize.y / 6);
    float l = dot(clamp(texelFetch(uScene, p, 0).rgb, 0.0, 1.0), vec3(.2126, .7152, .0722));
    total += l;
    peak = max(peak, l);
  }
  float energy = total / 12.0 * .7 + peak * .3;
  float previous = texelFetch(uHistory, ivec2(0), 0).r;
  float smoothEnergy = initialized == 0 ? energy : mix(previous, energy, .22);
  float pulse = initialized == 0 ? 0.0 : min(1.0, max(0.0, smoothEnergy - previous) * 4.0 + max(0.0, energy - smoothEnergy) * .45);
  color = vec4(smoothEnergy, pulse, 0.0, 1.0);
}
)";

const char *kGradeFragment = R"(#version 330 core
uniform sampler2D uScene;
uniform sampler2D uPreviousScene;
uniform float uSceneBlend;
uniform sampler2D uArt;
uniform sampler2D uArtPrev;
uniform sampler2D uPulse;
uniform vec3 palette[9];
uniform float paletteGrade;
uniform int gradeMode;
uniform vec2 resolution;
uniform float time;
uniform float artAspect;
uniform float artBlend;
uniform float artPresence;
uniform float artOpacity;
uniform float artScale;
uniform float artWarp;
uniform sampler2D uWarp;
uniform bool warpRepeat;
uniform float artKey;
uniform float artScreen;
uniform int effectMode;
uniform float effectBlend;
uniform float effectA;
uniform float effectB;
uniform float spinPhase;
uniform float bouncePhase;
uniform float bounceBlend;
uniform float pixelScale;
uniform float asciiScale;
uniform float cueSphere;
uniform float cueFlow;
uniform float cueRotate;
uniform float cueZoom;
uniform float cuePulse;
in vec2 vUV;
out vec4 color;
float luma(vec3 c) { return dot(c, vec3(0.2126, 0.7152, 0.0722)); }
float saturation(vec3 c) {
  float mx = max(c.r, max(c.g, c.b));
  float mn = min(c.r, min(c.g, c.b));
  return (mx - mn) / max(mx, 0.0001);
}
float hueOf(vec3 c) {
  float mx = max(c.r, max(c.g, c.b));
  float mn = min(c.r, min(c.g, c.b));
  float d = mx - mn;
  if (d <= 0.0001) { return -1.0; }
  d = max(d, 0.0001);
  float h = 0.0;
  if (mx == c.r) { h = mod((c.g - c.b) / d, 6.0); }
  else if (mx == c.g) { h = ((c.b - c.r) / d) + 2.0; }
  else { h = ((c.r - c.g) / d) + 4.0; }
  return fract(h / 6.0);
}
float hueDistance(float a, float b) {
  if (a < 0.0 || b < 0.0) { return 1.0; }
  float d = abs(a - b);
  return min(d, 1.0 - d);
}
vec3 nearestPaletteLuma(float sourceLuma) {
  vec3 chosen = palette[0];
  float best = abs(luma(chosen) - sourceLuma);
  for (int i = 1; i < 9; ++i) {
    float d = abs(luma(palette[i]) - sourceLuma);
    if (d < best) { best = d; chosen = palette[i]; }
  }
  return chosen;
}
vec3 nearestPaletteHue(vec3 source) {
  float h = hueOf(source);
  float sourceL = luma(source);
  float best = 10.0;
  vec3 chosen = palette[0];
  for (int i = 0; i < 9; ++i) {
    if (saturation(palette[i]) < 0.08) { continue; }
    float d = hueDistance(h, hueOf(palette[i])) + 0.12 * abs(luma(palette[i]) - sourceL);
    if (d < best) { best = d; chosen = palette[i]; }
  }
  return chosen;
}
vec3 grade(vec3 scene) {
  if (paletteGrade <= 0.001) { return scene; }
  float brightness = luma(scene);
  float sceneSat = saturation(scene);
  float sceneChroma = max(scene.r, max(scene.g, scene.b)) - min(scene.r, min(scene.g, scene.b));
  vec3 snapped = nearestPaletteHue(scene);
  vec3 snapTint = clamp(snapped * (brightness / max(luma(snapped), 0.001)), 0.0, 1.0);
  vec3 ramp = nearestPaletteLuma(brightness);
  vec3 rampTint = clamp(ramp * (brightness / max(luma(ramp), 0.001)), 0.0, 1.0);
  vec3 target;
  float tone;
  if (gradeMode == 0) {
    target = rampTint;
    tone = smoothstep(0.02, 0.28, brightness);
  } else {
    target = mix(rampTint, snapTint, smoothstep(0.04, 0.22, sceneSat));
    tone = smoothstep(0.015, 0.24, max(brightness, sceneChroma));
  }
  return mix(scene, target, clamp(paletteGrade, 0.0, 1.0) * tone);
}
vec4 artworkSample(vec2 uv) { return mix(texture(uArtPrev, uv), texture(uArt, uv), artBlend); }
vec3 sampleArtwork(vec2 uv) {
  vec4 c = artworkSample(uv);
  return c.a > 0.00001 ? c.rgb / c.a : vec3(0.0);
}
vec2 pixelatedUv(vec2 uv, float blockScale) {
  vec2 imagePixels = max(vec2(resolution.y * artAspect, resolution.y), vec2(1.0));
  vec2 block = max(vec2(blockScale), vec2(1.0));
  vec2 pixel = floor(uv * imagePixels / block) * block + block * 0.5;
  return clamp(pixel / imagePixels, 0.0, 1.0);
}
float characterGlyph(int n, vec2 p) {
  p = floor(p * vec2(4.0, 4.0) + 2.5);
  if (clamp(p.x, 0.0, 4.0) == p.x && clamp(p.y, 0.0, 4.0) == p.y) {
    int a = int(round(p.x) + 5.0 * round(p.y));
    return ((n >> a) & 1) == 1 ? 1.0 : 0.0;
  }
  return 0.0;
}
vec3 asciiArtwork(vec2 uv) {
  float cellScale = max(0.45, asciiScale);
  vec2 imagePixels = max(vec2(resolution.y * artAspect, resolution.y), vec2(1.0));
  vec2 pix = uv * imagePixels;
  vec2 cell = vec2(cellScale * 8.0);
  vec3 cellSource = sampleArtwork(clamp(floor(pix / cell) * cell / imagePixels, 0.0, 1.0));
  float gray = luma(cellSource);
  int n = 4096;
  if (gray > 0.2) { n = 65600; }
  if (gray > 0.3) { n = 332772; }
  if (gray > 0.4) { n = 15255086; }
  if (gray > 0.5) { n = 23385164; }
  if (gray > 0.6) { n = 15252014; }
  if (gray > 0.7) { n = 13199452; }
  if (gray > 0.8) { n = 11512810; }
  vec2 glyphUv = mod(pix / max(vec2(cellScale * 4.0), vec2(1.0)), vec2(2.0)) - vec2(1.0);
  return cellSource * characterGlyph(n, glyphUv) * max(0.45, gray * 1.35);
}
float artworkHash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
vec2 rotateArtworkUv(vec2 uv, float angle) {
  vec2 p = uv - 0.5;
  float ca = cos(angle);
  float sa = sin(angle);
  return vec2(p.x * ca - p.y * sa, p.x * sa + p.y * ca) + 0.5;
}
vec3 vinylArtwork(vec2 uv) {
  float crop = step(0.5, effectB);
  vec3 art = sampleArtwork(clamp(rotateArtworkUv(uv, spinPhase), 0.0, 1.0));
  float r = length(uv - 0.5);
  float disc = mix(1.0, 1.0 - smoothstep(0.47, 0.505, r), crop);
  float hole = mix(1.0, smoothstep(0.028, 0.044, r), crop);
  return art * disc * hole;
}
float vhsBar(float pos, float y, float width, float offset) {
  return smoothstep(pos - width, pos, y) * offset - smoothstep(pos, pos + width, y) * offset;
}
vec2 vhsUv(vec2 uv) {
  float wave = mix(0.002, 0.055, clamp(effectA, 0.0, 1.0));
  float noiseAmount = mix(0.0, 0.085, clamp(effectB, 0.0, 1.0));
  vec2 warped = uv;
  for (float i = 0.0; i < 0.72; i += 0.18) {
    float pos = fract(time * (0.07 + i * 0.11) + i * 1.37);
    float offset = sin(time * (0.55 + i) + i * 7.0) * wave;
    warped.x += vhsBar(pos, uv.y, 0.035 + 0.05 * i, offset);
  }
  float line = floor(uv.y * resolution.y / 3.0);
  warped.x += (artworkHash(vec2(line, floor(time * 24.0))) - 0.5) * noiseAmount;
  return clamp(warped, 0.0, 1.0);
}
vec3 vhsArtwork(vec2 uv) {
  vec2 warped = vhsUv(uv);
  float noiseAmount = mix(0.0, 0.085, clamp(effectB, 0.0, 1.0));
  float line = floor(uv.y * resolution.y / 3.0);
  float chroma = mix(0.0015, 0.018, clamp(effectB, 0.0, 1.0));
  float r = sampleArtwork(clamp(warped + vec2(chroma, 0.0), 0.0, 1.0)).r;
  float g = sampleArtwork(clamp(warped - vec2(chroma * 0.55, 0.0), 0.0, 1.0)).g;
  float b = sampleArtwork(warped).b;
  float scan = 0.86 + 0.14 * sin(uv.y * resolution.y * 1.7);
  float fleck = (artworkHash(vec2(uv.x * resolution.x, line + time * 60.0)) - 0.5) * noiseAmount * 1.7;
  return clamp(vec3(r, g, b) * scan + fleck, 0.0, 1.0);
}
vec2 sphereArtworkUv(vec2 uv, float amount) {
  float strength = clamp(amount, 0.0, 1.0);
  vec2 p = (uv - 0.5) * 2.0;
  float r = length(p);
  float z = sqrt(max(0.0, 1.0 - min(r, 1.0) * min(r, 1.0)));
  float sphereScale = 1.0 / max(1.0 + z, 0.001);
  float edgePull = mix(1.0, 1.10, smoothstep(0.55, 1.0, r));
  float ripple = sin(r * 11.0 - time * 0.8) * 0.018 * (1.0 - smoothstep(0.45, 1.0, r));
  return mix(uv, 0.5 + p * (sphereScale * edgePull + ripple) * 0.5, strength);
}
float sphereArtworkMask(vec2 uv, float rectMask, float amount) {
  float strength = clamp(amount, 0.0, 1.0);
  float r = length(uv * 2.0 - 1.0);
  float sphereMask = 1.0 - smoothstep(0.94, 1.01, r);
  float rim = smoothstep(0.72, 0.96, r) * (1.0 - smoothstep(0.96, 1.02, r));
  return rectMask * clamp(mix(1.0, max(sphereMask, rim * 0.72), strength), 0.0, 1.0);
}
void main() {
  vec3 scene = mix(texture(uPreviousScene, vUV).rgb, texture(uScene, vUV).rgb, uSceneBlend);
  vec3 composite = grade(scene);
  float opacity = clamp(artPresence * artOpacity, 0.0, 1.0);
  if (opacity <= 0.001) { color = vec4(composite, 1.0); return; }

  float pulse = texelFetch(uPulse, ivec2(0), 0).g;
  float viewAspect = resolution.x / max(resolution.y, 1.0);
  vec2 top = vec2(vUV.x, 1.0 - vUV.y);
  vec2 source = top;
  source += texture(uWarp, top).rg * clamp(artWarp, 0.0, 1.0);
  source = warpRepeat ? fract(source) : clamp(source, 0.0, 1.0);
  vec2 c = vec2(source.x, 1.0 - source.y) - 0.5;
  c.x *= viewAspect;
  float pulseScale = 1.0;

  float entry = smoothstep(0.0, 0.75, artPresence);
  float artHeight = max(mix(0.38, 1.25, clamp(artScale, 0.0, 1.0)) * pulseScale * mix(0.92, 1.0, entry), 0.05);
  float artWidth = artHeight * max(artAspect, 0.001);
  float fit = min(1.0, (viewAspect * 0.88) / max(artWidth, 0.001));
  artHeight *= fit;
  artWidth *= fit;
  vec2 local = c;
  local.y += (1.0 - entry) * 0.05;
  float fx = clamp(effectBlend, 0.0, 1.0);
  if (effectMode == 3) {
    vec2 room = max(vec2(viewAspect * 0.5, 0.5) - vec2(artWidth, artHeight) * 0.5, vec2(0.0));
    vec2 phase = fract(vec2(0.25) + vec2(bouncePhase * 0.23, bouncePhase * 0.31));
    vec2 bounce = abs(phase * 2.0 - 1.0) * 2.0 - 1.0;
    local -= bounce * room * fx * clamp(bounceBlend, 0.0, 1.0);
  }
  vec2 artUv = vec2(local.x / artWidth, local.y / artHeight) + 0.5;
  float rectMask = step(0.0, artUv.x) * step(artUv.x, 1.0) * step(0.0, artUv.y) * step(artUv.y, 1.0);
  float sphereAmount = 0.0;
  vec2 effectUv = clamp(sphereArtworkUv(artUv, sphereAmount), 0.0, 1.0);
  vec3 baseArt = sampleArtwork(effectUv);
  vec3 effectArt = baseArt;
  vec2 alphaUv = effectUv;
  if (effectMode == 1) { effectArt = vinylArtwork(effectUv); alphaUv = clamp(rotateArtworkUv(effectUv, spinPhase), 0.0, 1.0); }
  else if (effectMode == 2) { effectArt = vhsArtwork(effectUv); alphaUv = vhsUv(effectUv); }
  else if (effectMode == 4) { alphaUv = pixelatedUv(effectUv, pixelScale); effectArt = sampleArtwork(alphaUv); }
  else if (effectMode == 5) { effectArt = asciiArtwork(effectUv); }
  float baseAlpha = artworkSample(effectUv).a;
  float effectAlpha = artworkSample(alphaUv).a;
  float sourceAlpha = mix(baseAlpha, effectAlpha, fx);
  vec3 art = sourceAlpha > 0.00001 ? mix(baseArt * baseAlpha, effectArt * effectAlpha, fx) / sourceAlpha : vec3(0.0);

  float artMask = sphereArtworkMask(artUv, rectMask, sphereAmount);
  if (effectMode == 1 && effectB >= 0.5) {
    artMask *= mix(1.0, 1.0 - smoothstep(0.47, 0.505, length(effectUv - 0.5)), fx);
  }
  float keyAmount = clamp(artKey, 0.0, 1.0);
  float keyThreshold = mix(-0.01, 0.20, keyAmount);
  float keySoftness = mix(0.001, 0.12, keyAmount);
  float keyMask = mix(1.0, smoothstep(keyThreshold, keyThreshold + keySoftness, luma(art)), keyAmount);
  float artAlpha = clamp(opacity, 0.0, 1.0) * artMask * keyMask * sourceAlpha;
  float screenAmount = clamp(artScreen, 0.0, 1.0);
  vec3 result = composite * (1.0 - artAlpha * (1.0 - screenAmount)) + art * artAlpha * (1.0 - composite * screenAmount);
  color = vec4(clamp(result, 0.0, 1.0), 1.0);
}
)";

GLuint linkProgram(const char *vertex, const char *fragment) {
    GLuint program = glCreateProgram();
    GLuint vs = compile(GL_VERTEX_SHADER, vertex);
    GLuint fs = compile(GL_FRAGMENT_SHADER, fragment);
    glAttachShader(program, vs);
    glAttachShader(program, fs);
    glLinkProgram(program);
    glDeleteShader(vs);
    glDeleteShader(fs);
    GLint ok = GL_FALSE;
    glGetProgramiv(program, GL_LINK_STATUS, &ok);
    if (!ok) {
        char log[1024] = {0};
        glGetProgramInfoLog(program, sizeof(log), nullptr, log);
        std::fprintf(stderr, "render: shader link failed: %s\n", log);
    }
    return program;
}

// Preset-inspired warp cues from the preset source text (deadviz
// src/visuals/image.cpp detectCues). They describe what kind of motion a
// preset has, not its evaluated warp mesh.
struct Cues {
    float sphere = 0, flow = .35f, rotate = .15f, zoom = .25f, pulse = .65f;
};

Cues detectCues(std::string s) {
    if (s.empty()) return {};
    std::transform(s.begin(), s.end(), s.begin(), [](unsigned char c) { return (char)std::tolower(c); });
    auto has = [&](const char *v) { return s.find(v) != std::string::npos; };
    bool sphere = has("kugel") || has("sphere") || (has("tan(") && has("length(uv-.5)"));
    Cues c;
    c.sphere = sphere ? (has("normalize(uv-.5)") && has("comp_") && has("sampler_main") ? 1.f : .35f) : 0;
    c.flow = std::min(1.f, ((has("warp_") || has("shader_body")) ? .45f : 0) +
                               ((has("warp=") || has("fwarpscale") || has("fwarpanimspeed")) ? .35f : 0) +
                               ((has("dx=") || has("dy=") || has("movx") || has("movy")) ? .20f : 0));
    c.pulse = std::min(1.f, ((has("bass_att") || has("mid_att") || has("treb_att") || has("is_beat")) ? .75f : 0) +
                                ((has("pulse") || has("beat")) ? .25f : 0));
    c.rotate = std::min(1.f, ((has("rot=") || has("rott") || has("ang =") || has("ang=")) ? .65f : 0) +
                                 (has("sin(time") ? .20f : 0));
    c.zoom = std::min(1.f, ((has("zoom=") || has("fvideoechozoom") || has("fzoomexponent")) ? .55f : 0) +
                               (has("rad = rad*") ? .25f : 0));
    return c;
}

Cues readCues(const std::string &path) {
    FILE *f = std::fopen(path.c_str(), "rb");
    if (f == nullptr) return {};
    std::string text;
    char buf[65536];
    size_t n;
    while ((n = std::fread(buf, 1, sizeof(buf), f)) > 0 && text.size() < (4u << 20)) text.append(buf, n);
    std::fclose(f);
    return detectCues(text);
}

// Draws the projectM frame to the screen: graded toward the artwork palette,
// then the artwork itself on top. Palette and image changes blend over time;
// with no artwork both fade out.
class Compositor {
public:
    void init() {
        program_ = linkProgram(kGradeVertex, kGradeFragment);
        pulseProgram_ = linkProgram(kGradeVertex, kPulseFragment);
        glGenVertexArrays(1, &vao_);
        glGenFramebuffers(1, &pulseFbo_);
        for (GLuint *h : {&history_[0], &history_[1]}) {
            glGenTextures(1, h);
            glBindTexture(GL_TEXTURE_2D, *h);
            glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA16F, 1, 1, 0, GL_RGBA, GL_FLOAT, nullptr);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_NEAREST);
        }
        unsigned char clear[4] = {0, 0, 0, 0};
        empty_ = texture(clear, 1, 1);
        for (int i = 0; i < 9; ++i) current_[i] = from_[i] = to_[i] = {.5f, .5f, .5f};
    }

    void shutdown() {
        if (program_) glDeleteProgram(program_);
        if (pulseProgram_) glDeleteProgram(pulseProgram_);
        if (vao_) glDeleteVertexArrays(1, &vao_);
        if (pulseFbo_) glDeleteFramebuffers(1, &pulseFbo_);
        glDeleteTextures(2, history_);
        for (GLuint t : {art_, prev_, empty_}) {
            if (t) glDeleteTextures(1, &t);
        }
    }

    // rgba is top row first, straight alpha, tightly packed or with pitch.
    void setArtwork(const unsigned char *rgba, int width, int height, int pitch) {
        setPalette(extractPalette(rgba, width, height, pitch));
        std::vector<unsigned char> pixels((size_t)width * height * 4);
        for (int y = 0; y < height; ++y) {
            const unsigned char *src = rgba + (size_t)(height - 1 - y) * pitch;
            unsigned char *dst = pixels.data() + (size_t)y * width * 4;
            for (int x = 0; x < width; ++x) {
                unsigned a = src[x * 4 + 3];
                for (int k = 0; k < 3; ++k) dst[x * 4 + k] = (unsigned char)((src[x * 4 + k] * a + 127) / 255);
                dst[x * 4 + 3] = (unsigned char)a;
            }
        }
        if (prev_ && imageBlend_ < 0.5f) {
            glDeleteTextures(1, &art_);
        } else {
            if (prev_) glDeleteTextures(1, &prev_);
            prev_ = art_;
        }
        art_ = texture(pixels.data(), width, height);
        aspect_ = (float)width / (float)std::max(1, height);
        imageBlend_ = prev_ ? 0.0f : 1.0f;
        hasArt_ = true;
    }

    void clear() {
        hasPalette_ = false;
        hasArt_ = false;
    }

    void setCues(const Cues &cues) {
        cuesFrom_ = cues_;
        cuesTo_ = cues;
        cuesBlend_ = 0;
    }

    void draw(GLuint scene, GLuint previousScene, float sceneBlend, GLuint warpTexture, int repeat, int sceneW, int sceneH, int width, int height, double time, double dt, double cueSeconds,
              float grade, int mode, const ArtworkLook &look, float *published, bool *publishedActive) {
        float fdt = (float)dt;
        blend_ = std::min(1.0f, blend_ + fdt / 2.0f);
        float t = blend_ * blend_ * (3 - 2 * blend_);
        for (int i = 0; i < 9; ++i) {
            for (int k = 0; k < 3; ++k) current_[i][k] = from_[i][k] + (to_[i][k] - from_[i][k]) * t;
        }
        float target = hasPalette_ ? 1.0f : 0.0f;
        float step = fdt / 1.5f;
        active_ = target > active_ ? std::min(target, active_ + step) : std::max(target, active_ - step);

        cuesBlend_ = cueSeconds > 0.01 ? std::min(1.0f, cuesBlend_ + (float)(dt / cueSeconds)) : 1.0f;
        cues_ = mix(cuesFrom_, cuesTo_, cuesBlend_);
        imageBlend_ = std::min(1.0f, imageBlend_ + fdt * 4);
        if (imageBlend_ >= 1.0f && prev_) {
            glDeleteTextures(1, &prev_);
            prev_ = 0;
        }
        presence_ += ((hasArt_ ? 1.0f : 0.0f) - presence_) * std::min(1.0f, fdt * 8);
        if (!hasArt_ && presence_ < 0.001f) {
            presence_ = 0;
            for (GLuint *tex : {&art_, &prev_}) {
                if (*tex) glDeleteTextures(1, tex);
                *tex = 0;
            }
        }
        advanceEffect(look, fdt);

        glDisable(GL_BLEND);
        glDisable(GL_DEPTH_TEST);
        glDisable(GL_SCISSOR_TEST);
        glDisable(GL_CULL_FACE);
        glBindVertexArray(vao_);

        int next = 1 - history_index_;
        glBindFramebuffer(GL_FRAMEBUFFER, pulseFbo_);
        glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, history_[next], 0);
        glViewport(0, 0, 1, 1);
        glUseProgram(pulseProgram_);
        bind(0, scene);
        bind(1, history_[history_index_]);
        glUniform1i(glGetUniformLocation(pulseProgram_, "uScene"), 0);
        glUniform1i(glGetUniformLocation(pulseProgram_, "uHistory"), 1);
        glUniform2i(glGetUniformLocation(pulseProgram_, "sceneSize"), sceneW, sceneH);
        glUniform1i(glGetUniformLocation(pulseProgram_, "initialized"), pulseReady_ ? 1 : 0);
        glDrawArrays(GL_TRIANGLE_STRIP, 0, 4);
        history_index_ = next;
        pulseReady_ = true;

        glActiveTexture(GL_TEXTURE0);
        glBindTexture(GL_TEXTURE_2D, scene);
        glGenerateMipmap(GL_TEXTURE_2D);
        glBindFramebuffer(GL_FRAMEBUFFER, 0);
        glViewport(0, 0, width, height);
        glUseProgram(program_);
        bind(0, scene);
        bind(1, art_ ? art_ : empty_);
        bind(2, prev_ ? prev_ : (art_ ? art_ : empty_));
        bind(3, history_[history_index_]);
        glActiveTexture(GL_TEXTURE0);
        i("uScene", 0);
        glActiveTexture(GL_TEXTURE6);
        glBindTexture(GL_TEXTURE_2D, previousScene);
        i("uPreviousScene", 6);
        bind(7, warpTexture);
        i("uWarp", 7);
        i("warpRepeat", repeat);
        glUniform1f(glGetUniformLocation(program_, "uSceneBlend"), sceneBlend);
        glActiveTexture(GL_TEXTURE0);
        i("uArt", 1);
        i("uArtPrev", 2);
        i("uPulse", 3);
        glUniform3fv(glGetUniformLocation(program_, "palette"), 9, &current_[0][0]);
        f("paletteGrade", std::clamp(grade, 0.0f, 1.0f) * active_);
        i("gradeMode", mode);
        glUniform2f(glGetUniformLocation(program_, "resolution"), (float)width, (float)height);
        f("time", (float)std::fmod(time, 3600.0));
        f("artAspect", aspect_);
        f("artBlend", imageBlend_);
        f("artPresence", art_ ? presence_ : 0.0f);
        f("artOpacity", (float)std::clamp(look.opacity, 0.0, 1.0));
        f("artScale", (float)std::clamp(look.scale, 0.0, 1.0));
        f("artWarp", (float)std::clamp(look.warp, 0.0, 1.0));
        f("artKey", (float)std::clamp(look.key, 0.0, 1.0));
        f("artScreen", (float)std::clamp(look.screen, 0.0, 1.0));
        i("effectMode", visible_);
        f("effectBlend", effectBlend_);
        f("effectA", effectA_);
        f("effectB", effectB_);
        f("spinPhase", spin_);
        f("bouncePhase", bounce_);
        f("bounceBlend", bounceBlend_);
        f("pixelScale", kPixelSize * (float)height / 1080.0f);
        f("asciiScale", kAsciiSize * (float)height / 1080.0f);
        f("cueSphere", cues_.sphere);
        f("cueFlow", cues_.flow);
        f("cueRotate", cues_.rotate);
        f("cueZoom", cues_.zoom);
        f("cuePulse", cues_.pulse);
        glDrawArrays(GL_TRIANGLE_STRIP, 0, 4);
        glBindVertexArray(0);
        for (int n = 0; n < 9; ++n) {
            for (int k = 0; k < 3; ++k) published[n * 3 + k] = current_[n][k];
        }
        *publishedActive = hasPalette_;
    }

private:
    enum Effect { Off = 0, Vinyl = 1, VHS = 2, DVD = 3, Pixel = 4, ASCII = 5 };
    static constexpr float kVinylSpeed = .5f, kVHSWave = .5f, kVHSNoise = .5f, kDVDSpeed = .5f;
    static constexpr float kPixelSize = 16, kAsciiSize = 1;

    static Cues mix(Cues a, Cues b, float t) {
        return {a.sphere + (b.sphere - a.sphere) * t, a.flow + (b.flow - a.flow) * t,
                a.rotate + (b.rotate - a.rotate) * t, a.zoom + (b.zoom - a.zoom) * t,
                a.pulse + (b.pulse - a.pulse) * t};
    }

    static GLuint texture(const unsigned char *rgba, int width, int height) {
        GLuint tex = 0;
        glGenTextures(1, &tex);
        glBindTexture(GL_TEXTURE_2D, tex);
        glPixelStorei(GL_UNPACK_ALIGNMENT, 1);
        glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA8, width, height, 0, GL_RGBA, GL_UNSIGNED_BYTE, rgba);
        glGenerateMipmap(GL_TEXTURE_2D);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR_MIPMAP_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
        return tex;
    }

    // deadviz Renderer::render: effects fade in and out, and switching between
    // two effects restarts the fade on the new one.
    void advanceEffect(const ArtworkLook &look, float dt) {
        int effect = std::clamp(look.effect, 0, 5);
        if (effect != requested_) {
            if (effect != Off) {
                if (requested_ != Off) effectBlend_ = 0;
                visible_ = effect;
            }
            requested_ = effect;
        }
        float target = effect == Off ? 0.0f : 1.0f;
        effectBlend_ += (target - effectBlend_) * std::min(1.0f, dt * 7.5f);
        if (std::abs(target - effectBlend_) < .001f) effectBlend_ = target;
        if (effect == Off && effectBlend_ == 0) visible_ = Off;
        if (effect != Off) {
            effectA_ = effect == Vinyl ? kVinylSpeed : effect == VHS ? kVHSWave : kDVDSpeed;
            effectB_ = effect == Vinyl ? 1.0f : kVHSNoise;
        }
        if (visible_ == Vinyl) spin_ = std::fmod(spin_ + dt * (.05f + kVinylSpeed * 1.15f), 6.2831853f);
        if (visible_ == DVD) bounce_ = std::fmod(bounce_ + dt * (.05f + kDVDSpeed * .95f), 1000.f);
        bounceBlend_ += ((visible_ == DVD ? 1.0f : 0.0f) - bounceBlend_) * std::min(1.0f, dt * 2.5f);
    }

    void setPalette(const Palette &palette) {
        from_ = active_ > 0.001f ? current_ : palette;
        to_ = palette;
        blend_ = 0;
        hasPalette_ = true;
    }

    static void bind(int unit, GLuint tex) {
        glActiveTexture(GL_TEXTURE0 + unit);
        glBindTexture(GL_TEXTURE_2D, tex);
    }
    void f(const char *name, float v) { glUniform1f(glGetUniformLocation(program_, name), v); }
    void i(const char *name, int v) { glUniform1i(glGetUniformLocation(program_, name), v); }

    GLuint program_ = 0, pulseProgram_ = 0, vao_ = 0, pulseFbo_ = 0;
    GLuint history_[2] = {0, 0};
    int history_index_ = 0;
    bool pulseReady_ = false;
    GLuint art_ = 0, prev_ = 0, empty_ = 0;
    float aspect_ = 1, imageBlend_ = 1, presence_ = 0;
    bool hasArt_ = false;
    Palette current_{}, from_{}, to_{};
    float blend_ = 1;
    float active_ = 0;
    bool hasPalette_ = false;
    Cues cues_{}, cuesFrom_{}, cuesTo_{};
    float cuesBlend_ = 1;
    int requested_ = Off, visible_ = Off;
    float effectBlend_ = 0, effectA_ = 0, effectB_ = 0, spin_ = 0, bounce_ = 0, bounceBlend_ = 0;
};

int pickDisplay(int requested) {
    int count = SDL_GetNumVideoDisplays();
    for (int i = 0; i < count; i++) {
        SDL_Rect b{};
        SDL_GetDisplayBounds(i, &b);
        std::fprintf(stderr, "render: display %d %s at %d,%d %dx%d\n", i, SDL_GetDisplayName(i), b.x, b.y, b.w, b.h);
    }
    if (requested >= 0 && requested < count) return requested;
    int best = 0;
    long bestArea = -1;
    for (int i = 0; i < count; i++) {
        SDL_Rect b{};
        SDL_GetDisplayBounds(i, &b);
        long area = (long)b.w * b.h;
        if (area > bestArea) {
            bestArea = area;
            best = i;
        }
    }
    return best;
}

void onPresetFailed(const char *, const char *message, void *user) {
    *static_cast<std::string *>(user) = message ? message : "unknown error";
}

}  // namespace

extern "C" {

void v1z_set_frame_callback(v1z_frame_cb cb) { frameCallback = cb; }

void v1z_submit_frame(const unsigned char *pixels, int width, int height, int first, const float *uv, int warpW, int warpH, int repeat) {
    if (!pixels || width < 1 || height < 1 || width > 3840 || height > 2160) return;
    std::lock_guard<std::mutex> guard(shared.lock);
    bool fresh = first || (shared.frame && shared.frame->first);
    shared.frame = FrameUpdate{std::vector<unsigned char>(pixels, pixels + (size_t)width * height * 4), width, height, fresh, {}, 0, 0, 0};
    if (uv && warpW > 1 && warpH > 1 && warpW <= 257 && warpH <= 257) {
        shared.frame->uv.assign(uv, uv + warpW * warpH * 2);
        shared.frame->warpWidth = warpW; shared.frame->warpHeight = warpH; shared.frame->repeat = repeat;
    }
}

void v1z_set_preset_callback(v1z_preset_cb cb) { presetCallback = cb; }

void v1z_stop(void) {
    stopped = true;
    running = false;
}

void v1z_load_preset(const char *path) {
    std::lock_guard<std::mutex> guard(shared.lock);
    shared.preset = path ? path : "";
}

void v1z_push_pcm(const float *samples, int frames) {
    if (samples == nullptr || frames <= 0) return;
    std::lock_guard<std::mutex> guard(shared.lock);
    shared.pcm.insert(shared.pcm.end(), samples, samples + (size_t)frames * 2);
    if (shared.pcm.size() > kMaxQueuedFrames * 2) {
        shared.pcm.erase(shared.pcm.begin(), shared.pcm.end() - kMaxQueuedFrames * 2);
    }
}

void v1z_set_transition(double seconds) {
    std::lock_guard<std::mutex> guard(shared.lock);
    shared.transition = std::max(0.0, seconds);
}

void v1z_set_beat_sensitivity(double value) {
    std::lock_guard<std::mutex> guard(shared.lock);
    shared.beatSensitivity = std::clamp(value, 0.0, 5.0);
}

void v1z_set_blackout(int on) {
    std::lock_guard<std::mutex> guard(shared.lock);
    shared.blackout = on != 0;
}

void v1z_set_track(const unsigned char *jpeg, int jpeg_len, const char *title, const char *artist) {
    TrackUpdate update;
    if (jpeg != nullptr && jpeg_len > 0) update.jpeg.assign(jpeg, jpeg + jpeg_len);
    update.title = title ? title : "";
    update.artist = artist ? artist : "";
    std::lock_guard<std::mutex> guard(shared.lock);
    shared.track = std::move(update);
}

void v1z_set_detail(const char *detail) {
    std::lock_guard<std::mutex> guard(shared.lock);
    shared.detail = detail ? detail : "";
}

void v1z_set_hud(int visible) {
    std::lock_guard<std::mutex> guard(shared.lock);
    shared.hud = visible != 0;
}

void v1z_set_qr(const unsigned char *modules, int size, const char *label) {
    QrUpdate update;
    if (modules != nullptr && size > 0) update.modules.assign(modules, modules + (size_t)size * size);
    update.size = modules != nullptr ? size : 0;
    update.label = label ? label : "";
    std::lock_guard<std::mutex> guard(shared.lock);
    shared.qr = std::move(update);
}

void v1z_set_qr_visible(int visible) {
    std::lock_guard<std::mutex> guard(shared.lock);
    shared.qrVisible = visible != 0;
}

void v1z_set_recording(int on, double started) {
    std::lock_guard<std::mutex> guard(shared.lock);
    shared.recording = on != 0;
    shared.recordingStarted = started;
}

double v1z_fps(void) { return fps; }

void v1z_set_grade(double amount) {
    std::lock_guard<std::mutex> guard(shared.lock);
    shared.grade = std::clamp(amount, 0.0, 1.0);
}

void v1z_set_grade_mode(int mode) {
    std::lock_guard<std::mutex> guard(shared.lock);
    shared.gradeMode = mode == 1 ? 1 : 0;
}

void v1z_set_artwork(double opacity, double scale, double warp, double key, double screen, int effect) {
    std::lock_guard<std::mutex> guard(shared.lock);
    shared.artwork = {std::clamp(opacity, 0.0, 1.0), std::clamp(scale, 0.0, 1.0), std::clamp(warp, 0.0, 1.0),
                      std::clamp(key, 0.0, 1.0),     std::clamp(screen, 0.0, 1.0), std::clamp(effect, 0, 5)};
}

int v1z_get_palette(float *out27) {
    std::lock_guard<std::mutex> guard(shared.lock);
    std::copy(shared.palette, shared.palette + 27, out27);
    return shared.paletteActive ? 1 : 0;
}

void v1z_request_snapshot(int width, int height) {
    std::lock_guard<std::mutex> guard(shared.lock);
    shared.snapshotW = std::clamp(width, 16, 3840);
    shared.snapshotH = std::clamp(height, 16, 2160);
    shared.snapshotReadyW = shared.snapshotReadyH = 0;
}

int v1z_copy_snapshot(unsigned char *out, int capacity, int *width, int *height) {
    std::lock_guard<std::mutex> guard(shared.lock);
    if (shared.snapshotReadyW == 0) return 0;
    size_t bytes = (size_t)shared.snapshotReadyW * shared.snapshotReadyH * 4;
    if (out == nullptr || (size_t)capacity < bytes) return 0;
    std::copy(shared.snapshot.begin(), shared.snapshot.begin() + bytes, out);
    *width = shared.snapshotReadyW;
    *height = shared.snapshotReadyH;
    shared.snapshotReadyW = shared.snapshotReadyH = 0;
    return 1;
}

int v1z_run(const v1z_config *config) {
    if (stopped) return 0;
    running = true;
    if (SDL_Init(SDL_INIT_VIDEO) != 0) {
        std::fprintf(stderr, "render: SDL init failed: %s\n", SDL_GetError());
        return 1;
    }
    IMG_Init(IMG_INIT_JPG | IMG_INIT_PNG);
    TTF_Init();
    if (!config->windowed) SDL_ShowCursor(SDL_DISABLE);

    int display = pickDisplay(config->display);
    SDL_Rect bounds{};
    SDL_GetDisplayBounds(display, &bounds);
    SDL_GL_SetAttribute(SDL_GL_CONTEXT_MAJOR_VERSION, 3);
    SDL_GL_SetAttribute(SDL_GL_CONTEXT_MINOR_VERSION, 3);
    SDL_GL_SetAttribute(SDL_GL_CONTEXT_PROFILE_MASK, SDL_GL_CONTEXT_PROFILE_CORE);
    SDL_GL_SetAttribute(SDL_GL_DOUBLEBUFFER, 1);
#ifdef __APPLE__
    SDL_GL_SetAttribute(SDL_GL_CONTEXT_FLAGS, SDL_GL_CONTEXT_FORWARD_COMPATIBLE_FLAG);
#endif
    Uint32 flags = SDL_WINDOW_OPENGL | SDL_WINDOW_ALLOW_HIGHDPI;
    int windowW = bounds.w, windowH = bounds.h;
    if (config->windowed) {
        flags |= SDL_WINDOW_RESIZABLE;
        windowW = std::min(1280, bounds.w);
        windowH = windowW * 9 / 16;
    } else {
        flags |= SDL_WINDOW_FULLSCREEN_DESKTOP;
    }
    if (config->worker) {
        flags |= SDL_WINDOW_HIDDEN;
        windowW = config->width;
        windowH = config->height;
    }
    SDL_Window *window = SDL_CreateWindow("V1Z", SDL_WINDOWPOS_CENTERED_DISPLAY(display),
                                          SDL_WINDOWPOS_CENTERED_DISPLAY(display), windowW, windowH, flags);
    if (window == nullptr) {
        std::fprintf(stderr, "render: window failed: %s\n", SDL_GetError());
        SDL_Quit();
        return 1;
    }
    SDL_GLContext context = SDL_GL_CreateContext(window);
    if (context == nullptr) {
        std::fprintf(stderr, "render: GL context failed: %s\n", SDL_GetError());
        SDL_DestroyWindow(window);
        SDL_Quit();
        return 1;
    }
    SDL_GL_MakeCurrent(window, context);
    SDL_GL_SetSwapInterval(config->worker ? 0 : 1);

    int width = 0, height = 0;
    SDL_GL_GetDrawableSize(window, &width, &height);
    std::fprintf(stderr, "render: display %d drawable %dx%d GL %s (%s)\n", display, width, height,
                 (const char *)glGetString(GL_VERSION), (const char *)glGetString(GL_RENDERER));

    glGenFramebuffers(1, &warpCaptureFbo);
    glGenTextures(1, &warpCaptureTexture);
    glBindTexture(GL_TEXTURE_2D, warpCaptureTexture);
    glTexImage2D(GL_TEXTURE_2D, 0, GL_RG32F, warpWidth, warpHeight, 0, GL_RG, GL_FLOAT, nullptr);
    glBindFramebuffer(GL_FRAMEBUFFER, warpCaptureFbo);
    glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, warpCaptureTexture, 0);
    glBindFramebuffer(GL_FRAMEBUFFER, 0);
    projectm_v1z_set_warp_callback(captureWarp);
    GLuint artworkWarpTexture = 0;
    glGenTextures(1, &artworkWarpTexture);
    glBindTexture(GL_TEXTURE_2D, artworkWarpTexture);
    const float identity[] = {0, 0};
    glTexImage2D(GL_TEXTURE_2D, 0, GL_RG32F, 1, 1, 0, GL_RG, GL_FLOAT, identity);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
    bool hasWarp = false;
    int artworkRepeat = 0;
    double warpReceived = 0, warpResume = 0;

    projectm_handle pm = nullptr;
    std::string failure;
    if (config->worker || !config->external_frames) {
        pm = projectm_create_with_opengl_load_proc(
            [](const char *name, void *) -> void * { return SDL_GL_GetProcAddress(name); }, nullptr);
        if (pm == nullptr) {
            std::fprintf(stderr, "render: projectM failed to initialise\n");
            SDL_GL_DeleteContext(context);
            SDL_DestroyWindow(window);
            SDL_Quit();
            return 1;
        }
        projectm_set_preset_switch_failed_event_callback(pm, onPresetFailed, &failure);
        projectm_set_mesh_size(pm, 64, 48);
        projectm_set_fps(pm, 60);
        projectm_set_aspect_correction(pm, true);
        projectm_set_preset_locked(pm, true);
        projectm_set_preset_duration(pm, 1.0e6);
        projectm_set_hard_cut_enabled(pm, false);
        if (config->texture_dir && *config->texture_dir) {
            const char *paths[] = {config->texture_dir};
            projectm_set_texture_search_paths(pm, paths, 1);
        }
    }

    double scale = std::clamp(config->render_scale, 0.25, 1.0);
    int renderW = config->worker ? config->width : std::max(16, (int)std::lround(width * scale));
    int renderH = config->worker ? config->height : std::max(16, (int)std::lround(height * scale));
    GLuint fbo = 0, fboTexture = 0;
    {
        glGenFramebuffers(1, &fbo);
        glGenTextures(1, &fboTexture);
        glBindTexture(GL_TEXTURE_2D, fboTexture);
        glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA8, renderW, renderH, 0, GL_RGBA, GL_UNSIGNED_BYTE, nullptr);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR_MIPMAP_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        glBindFramebuffer(GL_FRAMEBUFFER, fbo);
        glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, fboTexture, 0);
        glClearColor(0, 0, 0, 1);
        glClear(GL_COLOR_BUFFER_BIT);
        glBindFramebuffer(GL_FRAMEBUFFER, 0);
    }
    if (pm) projectm_set_window_size(pm, (size_t)renderW, (size_t)renderH);
    std::fprintf(stderr, "render: projectM %dx%d\n", renderW, renderH);

    GLuint previousTexture = 0;
    glGenTextures(1, &previousTexture);
    std::vector<unsigned char> lastPixels;
    int previousW = 0;
    double blendStart = 0;
    Overlay overlay;
    overlay.init(*config, height);
    Compositor compositor;
    compositor.init();

    const double start = now();
    double last = start;
    double windowStart = start;
    int frames = 0;
    bool hasPreset = false;
    float brightness = 1.0f;
    GLuint snapFbo = 0, snapRbo = 0;
    int snapTexW = 0, snapTexH = 0;

    while (running && !stopped) {
        SDL_Event event;
        bool resized = false;
        while (SDL_PollEvent(&event)) {
            if (event.type == SDL_QUIT) running = false;
            if (event.type == SDL_WINDOWEVENT && event.window.event == SDL_WINDOWEVENT_SIZE_CHANGED) resized = true;
        }
        if (resized) {
            SDL_GL_GetDrawableSize(window, &width, &height);
            if (pm) {
                renderW = config->worker ? config->width : std::max(16, (int)std::lround(width * scale));
                renderH = config->worker ? config->height : std::max(16, (int)std::lround(height * scale));
                glBindTexture(GL_TEXTURE_2D, fboTexture);
                glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA8, renderW, renderH, 0, GL_RGBA, GL_UNSIGNED_BYTE, nullptr);
                projectm_set_window_size(pm, (size_t)renderW, (size_t)renderH);
            }
        }

        std::optional<FrameUpdate> frame;
        std::optional<std::string> preset;
        std::optional<TrackUpdate> track;
        std::optional<std::string> detail;
        std::vector<float> pcm;
        double transition, beat, recordingStarted, grade;
        int gradeMode;
        ArtworkLook artwork;
        bool blackout, hud, recording, qrVisible;
        std::optional<QrUpdate> qr;
        {
            std::lock_guard<std::mutex> guard(shared.lock);
            frame.swap(shared.frame);
            preset.swap(shared.preset);
            track.swap(shared.track);
            detail.swap(shared.detail);
            qr.swap(shared.qr);
            qrVisible = shared.qrVisible;
            pcm.swap(shared.pcm);
            transition = shared.transition;
            beat = shared.beatSensitivity;
            blackout = shared.blackout;
            hud = shared.hud;
            recording = shared.recording;
            recordingStarted = shared.recordingStarted;
            grade = shared.grade;
            gradeMode = shared.gradeMode;
            artwork = shared.artwork;
        }

        double t = now();
        double dt = std::min(0.1, std::max(0.0, t - last));
        last = t;

        if (pm) {
            projectm_set_soft_cut_duration(pm, transition);
            projectm_set_beat_sensitivity(pm, (float)beat);
            if (preset) {
                failure.clear();
                bool smooth = hasPreset && transition > 0.01;
                double begin = now();
                projectm_load_preset_file(pm, preset->c_str(), smooth);
                double ms = (now() - begin) * 1000.0;
                bool ok = failure.empty();
                if (ok) {
                    hasPreset = true;
                    warpResume = smooth ? t + transition : t;
                    compositor.setCues(readCues(*preset));
                }
                if (presetCallback) presetCallback(preset->c_str(), ok ? 1 : 0, failure.c_str(), ms);
            }
        }
        if (!pm && preset) compositor.setCues(readCues(*preset));
        if (track) {
            bool graded = false;
            if (!track->jpeg.empty()) {
                SDL_RWops *rw = SDL_RWFromConstMem(track->jpeg.data(), (int)track->jpeg.size());
                SDL_Surface *image = IMG_Load_RW(rw, 1);
                SDL_Surface *rgba = image ? SDL_ConvertSurfaceFormat(image, SDL_PIXELFORMAT_ABGR8888, 0) : nullptr;
                if (rgba != nullptr) {
                    compositor.setArtwork((const unsigned char *)rgba->pixels, rgba->w, rgba->h, rgba->pitch);
                    graded = true;
                    SDL_FreeSurface(rgba);
                }
                if (image != nullptr) SDL_FreeSurface(image);
            }
            if (!graded) compositor.clear();
            overlay.setTrack(*track);
        }
        if (detail) overlay.setDetail(*detail);
        if (qr) overlay.setQr(*qr);

        if (pm && !pcm.empty()) {
            size_t total = pcm.size() / 2;
            size_t chunk = std::max<size_t>(1, projectm_pcm_get_max_samples());
            for (size_t offset = 0; offset < total; offset += chunk) {
                size_t count = std::min(chunk, total - offset);
                projectm_pcm_add_float(pm, pcm.data() + offset * 2, (unsigned int)count, PROJECTM_STEREO);
            }
        }

        if (pm) {
            if (config->worker) projectm_set_frame_time(pm, t - start);
            glBindFramebuffer(GL_FRAMEBUFFER, fbo);
            glViewport(0, 0, renderW, renderH);
            glClearColor(0, 0, 0, 1);
            glClear(GL_COLOR_BUFFER_BIT);
            currentWarp.clear();
            projectm_v1z_set_warp_callback(config->worker || (artwork.opacity > 0 && artwork.warp > 0) ? captureWarp : nullptr);
            projectm_opengl_render_frame_fbo(pm, fbo);
            if (config->worker && frameCallback && hasPreset) {
                std::vector<unsigned char> pixels((size_t)renderW * renderH * 4);
                glBindFramebuffer(GL_FRAMEBUFFER, fbo);
                glReadPixels(0, 0, renderW, renderH, GL_RGBA, GL_UNSIGNED_BYTE, pixels.data());
                std::vector<unsigned char> top(pixels.size());
                size_t stride = (size_t)renderW * 4;
                for (int y = 0; y < renderH; y++) {
                    std::copy_n(pixels.data() + (renderH - 1 - y) * stride, stride, top.data() + y * stride);
                }
                frameCallback(top.data(), renderW, renderH, t - start, currentWarp.empty() ? nullptr : currentWarp.data(), warpWidth, warpHeight, currentRepeat);
            }
            if (config->worker) {
                double remaining = 1.0 / std::max(1, config->fps) - (now() - t);
                if (remaining > 0) SDL_Delay((Uint32)(remaining * 1000));
                continue;
            }
        }
        if (frame) {
            if (frame->first && !lastPixels.empty()) {
                glBindTexture(GL_TEXTURE_2D, previousTexture);
                glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA8, renderW, renderH, 0, GL_RGBA, GL_UNSIGNED_BYTE, lastPixels.data());
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
                previousW = renderW;
                blendStart = t;
            }
            renderW = frame->width;
            renderH = frame->height;
            size_t stride = (size_t)renderW * 4;
            lastPixels.resize(frame->pixels.size());
            for (int y = 0; y < renderH; y++) {
                std::copy_n(frame->pixels.data() + (renderH - 1 - y) * stride, stride, lastPixels.data() + y * stride);
            }
            glBindTexture(GL_TEXTURE_2D, fboTexture);
            glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA8, renderW, renderH, 0, GL_RGBA, GL_UNSIGNED_BYTE, lastPixels.data());
        }
        if (pm || frame) {
            const auto &uv = pm ? currentWarp : frame->uv;
            int w = pm ? warpWidth : frame->warpWidth;
            int h = pm ? warpHeight : frame->warpHeight;
            hasWarp = !uv.empty() && t >= warpResume;
            warpReceived = t;
            artworkRepeat = pm ? currentRepeat : frame->repeat;
            if (hasWarp) {
                std::vector<float> displacement(uv);
                for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) {
                    displacement[(y * w + x) * 2] -= (x + 0.5f) / w;
                    displacement[(y * w + x) * 2 + 1] -= (y + 0.5f) / h;
                }
                glBindTexture(GL_TEXTURE_2D, artworkWarpTexture);
                glTexImage2D(GL_TEXTURE_2D, 0, GL_RG32F, w, h, 0, GL_RG, GL_FLOAT, displacement.data());
            }
        }
        if (t - warpReceived > 0.5) hasWarp = false;
        if (!hasWarp) {
            glBindTexture(GL_TEXTURE_2D, artworkWarpTexture);
            glTexImage2D(GL_TEXTURE_2D, 0, GL_RG32F, 1, 1, 0, GL_RG, GL_FLOAT, identity);
            artworkRepeat = 0;
        }
        {
            float published[27];
            bool active = false;
            compositor.draw(fboTexture, previousW ? previousTexture : fboTexture, previousW && transition > 0.01 ? (float)std::clamp((t-blendStart)/transition,0.0,1.0) : 1.f, artworkWarpTexture, artworkRepeat, renderW, renderH, width, height, t - start, dt, transition, (float)grade, gradeMode, artwork,
                             published, &active);
            std::lock_guard<std::mutex> guard(shared.lock);
            std::copy(published, published + 27, shared.palette);
            shared.paletteActive = active;
        }

        float target = blackout ? 0.0f : 1.0f;
        float step = (float)(dt / 0.35);
        brightness = target > brightness ? std::min(target, brightness + step) : std::max(target, brightness - step);

        glBindFramebuffer(GL_FRAMEBUFFER, 0);
        glViewport(0, 0, width, height);
        overlay.draw(width, height, dt, hud, recording, recordingStarted, qrVisible, 1.0f - brightness);

        int snapW = 0, snapH = 0;
        {
            std::lock_guard<std::mutex> guard(shared.lock);
            snapW = shared.snapshotW;
            snapH = shared.snapshotH;
            shared.snapshotW = shared.snapshotH = 0;
        }
        if (snapW > 0) {
            if (snapW != snapTexW || snapH != snapTexH) {
                if (snapFbo == 0) {
                    glGenFramebuffers(1, &snapFbo);
                    glGenRenderbuffers(1, &snapRbo);
                }
                glBindRenderbuffer(GL_RENDERBUFFER, snapRbo);
                glRenderbufferStorage(GL_RENDERBUFFER, GL_RGBA8, snapW, snapH);
                glBindFramebuffer(GL_FRAMEBUFFER, snapFbo);
                glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_RENDERBUFFER, snapRbo);
                snapTexW = snapW;
                snapTexH = snapH;
            }
            glBindFramebuffer(GL_READ_FRAMEBUFFER, 0);
            glBindFramebuffer(GL_DRAW_FRAMEBUFFER, snapFbo);
            glBlitFramebuffer(0, 0, width, height, 0, 0, snapW, snapH, GL_COLOR_BUFFER_BIT, GL_LINEAR);
            glBindFramebuffer(GL_READ_FRAMEBUFFER, snapFbo);
            std::vector<unsigned char> pixels((size_t)snapW * snapH * 4);
            glPixelStorei(GL_PACK_ALIGNMENT, 1);
            glReadPixels(0, 0, snapW, snapH, GL_RGBA, GL_UNSIGNED_BYTE, pixels.data());
            glBindFramebuffer(GL_FRAMEBUFFER, 0);
            std::vector<unsigned char> flipped(pixels.size());
            size_t row = (size_t)snapW * 4;
            for (int y = 0; y < snapH; y++) {
                std::copy_n(pixels.data() + (size_t)(snapH - 1 - y) * row, row, flipped.data() + (size_t)y * row);
            }
            std::lock_guard<std::mutex> guard(shared.lock);
            shared.snapshot.swap(flipped);
            shared.snapshotReadyW = snapW;
            shared.snapshotReadyH = snapH;
        }

        SDL_GL_SwapWindow(window);

        frames++;
        double after = now();
        if (after - windowStart >= 1.0) {
            fps = frames / (after - windowStart);
            frames = 0;
            windowStart = after;
        }
    }

    overlay.shutdown();
    compositor.shutdown();
    if (snapFbo) {
        glDeleteFramebuffers(1, &snapFbo);
        glDeleteRenderbuffers(1, &snapRbo);
    }
    if (fbo) {
        glDeleteFramebuffers(1, &fbo);
        glDeleteTextures(1, &fboTexture);
    }
    if (pm) projectm_destroy(pm);
    projectm_v1z_set_warp_callback(nullptr);
    glDeleteTextures(1, &artworkWarpTexture);
    glDeleteTextures(1, &warpCaptureTexture);
    glDeleteFramebuffers(1, &warpCaptureFbo);
    glDeleteTextures(1, &previousTexture);
    SDL_GL_DeleteContext(context);
    SDL_DestroyWindow(window);
    TTF_Quit();
    IMG_Quit();
    SDL_Quit();
    return 0;
}

}  // extern "C"
