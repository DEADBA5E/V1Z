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
#include <chrono>
#include <cmath>
#include <cstdio>
#include <ctime>
#include <map>
#include <mutex>
#include <optional>
#include <string>
#include <vector>

namespace {

std::atomic<bool> running{false};
std::atomic<bool> stopped{false};
std::atomic<double> fps{0};
v1z_preset_cb presetCallback = nullptr;

struct TrackUpdate {
    std::vector<unsigned char> jpeg;
    std::string title;
    std::string artist;
};

struct Shared {
    std::mutex lock;
    std::optional<std::string> preset;
    std::vector<float> pcm;
    std::optional<TrackUpdate> track;
    std::optional<std::string> detail;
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
        return true;
    }

    void shutdown() {
        art_.release();
        title_.release();
        artist_.release();
        detail_.release();
        rec_.release();
        for (TTF_Font *f : {titleFont_, artistFont_, detailFont_, recFont_}) {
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

    void setDetail(const std::string &detail) {
        if (detail == detailText_) return;
        detailText_ = detail;
        text(detail_, detailFont_, detail);
    }

    void draw(int width, int height, double dt, bool hud, bool recording, double recordingStarted, float blackout) {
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

    GLuint program_ = 0;
    GLuint vao_ = 0;
    float scale_ = 1;
    TTF_Font *titleFont_ = nullptr;
    TTF_Font *artistFont_ = nullptr;
    TTF_Font *detailFont_ = nullptr;
    TTF_Font *recFont_ = nullptr;
    Texture art_, title_, artist_, detail_, rec_;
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

const char *kGradeFragment = R"(#version 330 core
uniform sampler2D uScene;
uniform vec3 palette[9];
uniform float paletteGrade;
uniform int gradeMode;
in vec2 vUV;
out vec4 color;
float luma(vec3 c) { return dot(c, vec3(0.2126, 0.7152, 0.0722)); }
float saturation(vec3 c) {
  float mx = max(c.r, max(c.g, c.b));
  float mn = min(c.r, min(c.g, c.b));
  return mx <= 0.0001 ? 0.0 : (mx - mn) / mx;
}
float hueOf(vec3 c) {
  float mx = max(c.r, max(c.g, c.b));
  float mn = min(c.r, min(c.g, c.b));
  float d = mx - mn;
  if (d <= 0.0001) { return -1.0; }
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
void main() {
  vec3 scene = texture(uScene, vUV).rgb;
  if (paletteGrade <= 0.001) { color = vec4(scene, 1.0); return; }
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
    // DEADCA7 Linux visualizer: recolour by brightness only.
    target = rampTint;
    tone = smoothstep(0.02, 0.28, brightness);
  } else {
    // DEADCA7 Mac renderer: keep hue where the palette has one nearby.
    target = mix(rampTint, snapTint, smoothstep(0.04, 0.22, sceneSat));
    tone = smoothstep(0.015, 0.24, max(brightness, sceneChroma));
  }
  color = vec4(mix(scene, target, clamp(paletteGrade, 0.0, 1.0) * tone), 1.0);
}
)";

// Draws the projectM frame to the screen, graded toward the artwork palette.
// Palette changes blend over a couple of seconds; with no artwork the grade
// fades out.
class Grader {
public:
    void init() {
        program_ = glCreateProgram();
        GLuint vs = compile(GL_VERTEX_SHADER, kGradeVertex);
        GLuint fs = compile(GL_FRAGMENT_SHADER, kGradeFragment);
        glAttachShader(program_, vs);
        glAttachShader(program_, fs);
        glLinkProgram(program_);
        glDeleteShader(vs);
        glDeleteShader(fs);
        glGenVertexArrays(1, &vao_);
        for (int i = 0; i < 9; ++i) current_[i] = from_[i] = to_[i] = {.5f, .5f, .5f};
    }

    void shutdown() {
        if (program_) glDeleteProgram(program_);
        if (vao_) glDeleteVertexArrays(1, &vao_);
    }

    void setPalette(const Palette &palette) {
        from_ = active_ > 0.001f ? current_ : palette;
        to_ = palette;
        blend_ = 0;
        hasPalette_ = true;
    }

    void clear() { hasPalette_ = false; }

    // Returns the palette strength actually applied, for reporting.
    void draw(GLuint scene, int width, int height, double dt, float grade, int mode, float *published, bool *publishedActive) {
        blend_ = std::min(1.0f, blend_ + (float)(dt / 2.0));
        float t = blend_ * blend_ * (3 - 2 * blend_);
        for (int i = 0; i < 9; ++i) {
            for (int k = 0; k < 3; ++k) current_[i][k] = from_[i][k] + (to_[i][k] - from_[i][k]) * t;
        }
        float target = hasPalette_ ? 1.0f : 0.0f;
        float step = (float)(dt / 1.5);
        active_ = target > active_ ? std::min(target, active_ + step) : std::max(target, active_ - step);

        glBindFramebuffer(GL_FRAMEBUFFER, 0);
        glViewport(0, 0, width, height);
        glDisable(GL_BLEND);
        glUseProgram(program_);
        glActiveTexture(GL_TEXTURE0);
        glBindTexture(GL_TEXTURE_2D, scene);
        glUniform1i(glGetUniformLocation(program_, "uScene"), 0);
        glUniform3fv(glGetUniformLocation(program_, "palette"), 9, &current_[0][0]);
        glUniform1f(glGetUniformLocation(program_, "paletteGrade"), std::clamp(grade, 0.0f, 1.0f) * active_);
        glUniform1i(glGetUniformLocation(program_, "gradeMode"), mode);
        glBindVertexArray(vao_);
        glDrawArrays(GL_TRIANGLE_STRIP, 0, 4);
        glBindVertexArray(0);
        for (int i = 0; i < 9; ++i) {
            for (int k = 0; k < 3; ++k) published[i * 3 + k] = current_[i][k];
        }
        *publishedActive = hasPalette_;
    }

private:
    GLuint program_ = 0;
    GLuint vao_ = 0;
    Palette current_{}, from_{}, to_{};
    float blend_ = 1;
    float active_ = 0;
    bool hasPalette_ = false;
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
    SDL_GL_SetSwapInterval(1);

    int width = 0, height = 0;
    SDL_GL_GetDrawableSize(window, &width, &height);
    std::fprintf(stderr, "render: display %d drawable %dx%d GL %s (%s)\n", display, width, height,
                 (const char *)glGetString(GL_VERSION), (const char *)glGetString(GL_RENDERER));

    projectm_handle pm = projectm_create_with_opengl_load_proc(
        [](const char *name, void *) -> void * { return SDL_GL_GetProcAddress(name); }, nullptr);
    if (pm == nullptr) {
        std::fprintf(stderr, "render: projectM failed to initialise\n");
        SDL_GL_DeleteContext(context);
        SDL_DestroyWindow(window);
        SDL_Quit();
        return 1;
    }
    std::string failure;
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

    double scale = std::clamp(config->render_scale, 0.25, 1.0);
    int renderW = std::max(16, (int)std::lround(width * scale));
    int renderH = std::max(16, (int)std::lround(height * scale));
    GLuint fbo = 0, fboTexture = 0;
    {
        glGenFramebuffers(1, &fbo);
        glGenTextures(1, &fboTexture);
        glBindTexture(GL_TEXTURE_2D, fboTexture);
        glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA8, renderW, renderH, 0, GL_RGBA, GL_UNSIGNED_BYTE, nullptr);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        glBindFramebuffer(GL_FRAMEBUFFER, fbo);
        glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, fboTexture, 0);
        glBindFramebuffer(GL_FRAMEBUFFER, 0);
    }
    projectm_set_window_size(pm, (size_t)renderW, (size_t)renderH);
    std::fprintf(stderr, "render: projectM %dx%d\n", renderW, renderH);

    Overlay overlay;
    overlay.init(*config, height);
    Grader grader;
    grader.init();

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
            renderW = std::max(16, (int)std::lround(width * scale));
            renderH = std::max(16, (int)std::lround(height * scale));
            glBindTexture(GL_TEXTURE_2D, fboTexture);
            glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA8, renderW, renderH, 0, GL_RGBA, GL_UNSIGNED_BYTE, nullptr);
            projectm_set_window_size(pm, (size_t)renderW, (size_t)renderH);
        }

        std::optional<std::string> preset;
        std::optional<TrackUpdate> track;
        std::optional<std::string> detail;
        std::vector<float> pcm;
        double transition, beat, recordingStarted, grade;
        int gradeMode;
        bool blackout, hud, recording;
        {
            std::lock_guard<std::mutex> guard(shared.lock);
            preset.swap(shared.preset);
            track.swap(shared.track);
            detail.swap(shared.detail);
            pcm.swap(shared.pcm);
            transition = shared.transition;
            beat = shared.beatSensitivity;
            blackout = shared.blackout;
            hud = shared.hud;
            recording = shared.recording;
            recordingStarted = shared.recordingStarted;
            grade = shared.grade;
            gradeMode = shared.gradeMode;
        }

        double t = now();
        double dt = std::min(0.1, std::max(0.0, t - last));
        last = t;

        projectm_set_soft_cut_duration(pm, transition);
        projectm_set_beat_sensitivity(pm, (float)beat);
        if (preset) {
            failure.clear();
            bool smooth = hasPreset && transition > 0.01;
            double begin = now();
            projectm_load_preset_file(pm, preset->c_str(), smooth);
            double ms = (now() - begin) * 1000.0;
            bool ok = failure.empty();
            if (ok) hasPreset = true;
            if (presetCallback) presetCallback(preset->c_str(), ok ? 1 : 0, failure.c_str(), ms);
        }
        if (track) {
            bool graded = false;
            if (!track->jpeg.empty()) {
                SDL_RWops *rw = SDL_RWFromConstMem(track->jpeg.data(), (int)track->jpeg.size());
                SDL_Surface *image = IMG_Load_RW(rw, 1);
                SDL_Surface *rgba = image ? SDL_ConvertSurfaceFormat(image, SDL_PIXELFORMAT_ABGR8888, 0) : nullptr;
                if (rgba != nullptr) {
                    grader.setPalette(extractPalette((const unsigned char *)rgba->pixels, rgba->w, rgba->h, rgba->pitch));
                    graded = true;
                    SDL_FreeSurface(rgba);
                }
                if (image != nullptr) SDL_FreeSurface(image);
            }
            if (!graded) grader.clear();
            overlay.setTrack(*track);
        }
        if (detail) overlay.setDetail(*detail);

        if (!pcm.empty()) {
            size_t total = pcm.size() / 2;
            size_t chunk = std::max<size_t>(1, projectm_pcm_get_max_samples());
            for (size_t offset = 0; offset < total; offset += chunk) {
                size_t count = std::min(chunk, total - offset);
                projectm_pcm_add_float(pm, pcm.data() + offset * 2, (unsigned int)count, PROJECTM_STEREO);
            }
        }

        projectm_set_frame_time(pm, t - start);
        glBindFramebuffer(GL_FRAMEBUFFER, fbo);
        glViewport(0, 0, renderW, renderH);
        glClearColor(0, 0, 0, 1);
        glClear(GL_COLOR_BUFFER_BIT);
        projectm_opengl_render_frame_fbo(pm, fbo);
        {
            float published[27];
            bool active = false;
            grader.draw(fboTexture, width, height, dt, (float)grade, gradeMode, published, &active);
            std::lock_guard<std::mutex> guard(shared.lock);
            std::copy(published, published + 27, shared.palette);
            shared.paletteActive = active;
        }

        float target = blackout ? 0.0f : 1.0f;
        float step = (float)(dt / 0.35);
        brightness = target > brightness ? std::min(target, brightness + step) : std::max(target, brightness - step);

        glBindFramebuffer(GL_FRAMEBUFFER, 0);
        glViewport(0, 0, width, height);
        overlay.draw(width, height, dt, hud, recording, recordingStarted, 1.0f - brightness);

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
    grader.shutdown();
    if (snapFbo) {
        glDeleteFramebuffers(1, &snapFbo);
        glDeleteRenderbuffers(1, &snapRbo);
    }
    if (fbo) {
        glDeleteFramebuffers(1, &fbo);
        glDeleteTextures(1, &fboTexture);
    }
    projectm_destroy(pm);
    SDL_GL_DeleteContext(context);
    SDL_DestroyWindow(window);
    TTF_Quit();
    IMG_Quit();
    SDL_Quit();
    return 0;
}

}  // extern "C"
