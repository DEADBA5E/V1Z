#import "VJEngine.h"

#import <OpenGL/gl3.h>
#include <projectM-4/projectM.h>

#include <atomic>
#include <cmath>
#include <mutex>
#include <string>
#include <unistd.h>
#include <vector>

static const double kSampleRate = 44100.0;
static const size_t kMaxQueuedFrames = 8192;

static double VJNow() {
    return CACurrentMediaTime();
}

static void *VJLoadProc(const char *name, void *) {
    static CFBundleRef bundle = CFBundleGetBundleWithIdentifier(CFSTR("com.apple.opengl"));
    if (bundle == nullptr || name == nullptr) {
        return nullptr;
    }
    CFStringRef symbol = CFStringCreateWithCString(kCFAllocatorDefault, name, kCFStringEncodingASCII);
    if (symbol == nullptr) {
        return nullptr;
    }
    void *pointer = CFBundleGetFunctionPointerForName(bundle, symbol);
    CFRelease(symbol);
    return pointer;
}

static NSOpenGLPixelFormat *VJPixelFormat() {
    static NSOpenGLPixelFormat *format;
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        NSOpenGLPixelFormatAttribute attrs[] = {
            NSOpenGLPFAOpenGLProfile, NSOpenGLProfileVersion4_1Core,
            NSOpenGLPFAAccelerated,
            NSOpenGLPFADoubleBuffer,
            NSOpenGLPFAColorSize, 24,
            NSOpenGLPFAAlphaSize, 8,
            NSOpenGLPFADepthSize, 24,
            NSOpenGLPFAAllowOfflineRenderers,
            0,
        };
        format = [[NSOpenGLPixelFormat alloc] initWithAttributes:attrs];
    });
    return format;
}

static GLuint VJCompile(GLenum type, const char *source) {
    GLuint shader = glCreateShader(type);
    glShaderSource(shader, 1, &source, nullptr);
    glCompileShader(shader);
    GLint ok = GL_FALSE;
    glGetShaderiv(shader, GL_COMPILE_STATUS, &ok);
    if (!ok) {
        char log[1024] = {0};
        glGetShaderInfoLog(shader, sizeof(log), nullptr, log);
        NSLog(@"V1Z shader compile failed: %s", log);
    }
    return shader;
}

@interface VJEngine ()
@property (nonatomic, readonly) NSOpenGLContext *context;
- (void)addSurface:(VJSurfaceView *)surface;
- (void)removeSurface:(VJSurfaceView *)surface;
@end

#pragma mark - Surface

@implementation VJSurfaceView {
    std::atomic<int> _backingWidth;
    std::atomic<int> _backingHeight;
    std::atomic<bool> _attached;
    GLuint _program;
    GLuint _vao;
    GLint _uniformScale;
    GLint _uniformBrightness;
    GLint _uniformTexture;
    GLint _uniformPalette;
    GLint _uniformGrade;
    GLint _uniformGradeMode;
    NSCursor *_blankCursor;
}

- (instancetype)initWithVsync:(BOOL)vsync {
    NSOpenGLPixelFormat *format = VJPixelFormat();
    self = [super initWithFrame:NSMakeRect(0, 0, 640, 360) pixelFormat:format];
    if (self) {
        self.openGLContext = [[NSOpenGLContext alloc] initWithFormat:format shareContext:VJEngine.shared.context];
        self.wantsBestResolutionOpenGLSurface = YES;
        self.vsync = vsync;
    }
    return self;
}

- (instancetype)initWithFrame:(NSRect)frameRect {
    return [self initWithVsync:NO];
}

- (void)setVsync:(BOOL)vsync {
    _vsync = vsync;
    GLint interval = vsync ? 1 : 0;
    [self.openGLContext setValues:&interval forParameter:NSOpenGLContextParameterSwapInterval];
}

- (void)setHidesCursor:(BOOL)hidesCursor {
    _hidesCursor = hidesCursor;
    [self.window invalidateCursorRectsForView:self];
}

- (BOOL)isOpaque {
    return YES;
}

- (BOOL)acceptsFirstMouse:(NSEvent *)event {
    return YES;
}

- (void)resetCursorRects {
    if (!_hidesCursor) {
        return;
    }
    if (_blankCursor == nil) {
        NSImage *image = [[NSImage alloc] initWithSize:NSMakeSize(1, 1)];
        _blankCursor = [[NSCursor alloc] initWithImage:image hotSpot:NSZeroPoint];
    }
    [self addCursorRect:self.bounds cursor:_blankCursor];
}

- (void)storeBackingSize {
    NSRect backing = [self convertRectToBacking:self.bounds];
    _backingWidth = (int)backing.size.width;
    _backingHeight = (int)backing.size.height;
}

- (void)update {
    CGLContextObj cgl = self.openGLContext.CGLContextObj;
    CGLLockContext(cgl);
    [super update];
    CGLUnlockContext(cgl);
}

- (void)reshape {
    [super reshape];
    [self storeBackingSize];
}

- (void)viewDidChangeBackingProperties {
    [super viewDidChangeBackingProperties];
    [self storeBackingSize];
}

- (void)viewDidMoveToWindow {
    [super viewDidMoveToWindow];
    if (self.window != nil) {
        [self storeBackingSize];
        [VJEngine.shared addSurface:self];
        self.needsDisplay = YES;
    } else {
        _attached = false;
        [VJEngine.shared removeSurface:self];
    }
}

// NSOpenGLView attaches its context to the view when it first draws; after
// that the render thread presents into it directly.
- (void)drawRect:(NSRect)dirtyRect {
    (void)dirtyRect;
    _attached = true;
}

- (BOOL)isPresenting {
    return _attached.load();
}

- (void)buildProgram {
    const char *vertex =
        "#version 410 core\n"
        "uniform vec2 uScale;\n"
        "out vec2 vUV;\n"
        "void main() {\n"
        "  vec2 p = vec2((gl_VertexID & 1) != 0 ? 1.0 : -1.0, (gl_VertexID & 2) != 0 ? 1.0 : -1.0);\n"
        "  vUV = p * 0.5 + 0.5;\n"
        "  gl_Position = vec4(p * uScale, 0.0, 1.0);\n"
        "}\n";
    // The projector's palette grade (backend/render.cpp), so a cued preset
    // looks the way it will once taken.
    const char *fragment = R"(#version 410 core
uniform sampler2D uTexture;
uniform float uBrightness;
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
void main() { color = vec4(grade(texture(uTexture, vUV).rgb) * uBrightness, 1.0); }
)";
    GLuint vs = VJCompile(GL_VERTEX_SHADER, vertex);
    GLuint fs = VJCompile(GL_FRAGMENT_SHADER, fragment);
    _program = glCreateProgram();
    glAttachShader(_program, vs);
    glAttachShader(_program, fs);
    glLinkProgram(_program);
    glDeleteShader(vs);
    glDeleteShader(fs);
    _uniformScale = glGetUniformLocation(_program, "uScale");
    _uniformBrightness = glGetUniformLocation(_program, "uBrightness");
    _uniformTexture = glGetUniformLocation(_program, "uTexture");
    _uniformPalette = glGetUniformLocation(_program, "palette");
    _uniformGrade = glGetUniformLocation(_program, "paletteGrade");
    _uniformGradeMode = glGetUniformLocation(_program, "gradeMode");
    glGenVertexArrays(1, &_vao);
}

// Render thread only.
- (void)presentTexture:(GLuint)texture width:(int)textureWidth height:(int)textureHeight brightness:(float)brightness
                palette:(const float *)palette grade:(float)grade mode:(int)mode {
    if (!_attached) {
        return;
    }
    int width = _backingWidth;
    int height = _backingHeight;
    if (width <= 0 || height <= 0) {
        return;
    }
    NSOpenGLContext *context = self.openGLContext;
    CGLContextObj cgl = context.CGLContextObj;
    CGLLockContext(cgl);
    [context makeCurrentContext];
    if (_program == 0) {
        [self buildProgram];
    }
    glBindFramebuffer(GL_FRAMEBUFFER, 0);
    glViewport(0, 0, width, height);
    glClearColor(0, 0, 0, 1);
    glClear(GL_COLOR_BUFFER_BIT);
    if (texture != 0 && brightness > 0.001f && textureWidth > 0 && textureHeight > 0) {
        float viewAspect = (float)width / (float)height;
        float textureAspect = (float)textureWidth / (float)textureHeight;
        float sx = 1, sy = 1;
        if (textureAspect > viewAspect) {
            sy = viewAspect / textureAspect;
        } else {
            sx = textureAspect / viewAspect;
        }
        glUseProgram(_program);
        glUniform2f(_uniformScale, sx, sy);
        glUniform1f(_uniformBrightness, brightness);
        glUniform1i(_uniformTexture, 0);
        glUniform3fv(_uniformPalette, 9, palette);
        glUniform1f(_uniformGrade, grade);
        glUniform1i(_uniformGradeMode, mode);
        glActiveTexture(GL_TEXTURE0);
        glBindTexture(GL_TEXTURE_2D, texture);
        glBindVertexArray(_vao);
        glDrawArrays(GL_TRIANGLE_STRIP, 0, 4);
        glBindVertexArray(0);
    }
    [context flushBuffer];
    CGLUnlockContext(cgl);
}

@end

#pragma mark - Engine

static void VJPresetFailed(const char *filename, const char *message, void *userData);

@implementation VJEngine {
    NSOpenGLContext *_context;
    projectm_handle _projectM;
    NSString *_errorMessage;

    NSThread *_thread;
    std::atomic<bool> _running;

    // Guarded by _lock.
    std::mutex _lock;
    NSString *_pendingPreset;
    NSArray<NSString *> *_pendingTexturePaths;
    NSMutableArray<VJSurfaceView *> *_surfaces;
    std::vector<float> _pcm;

    std::atomic<int> _renderWidth;
    std::atomic<int> _renderHeight;
    std::atomic<double> _transitionSeconds;
    std::atomic<double> _beatSensitivity;
    std::atomic<bool> _blackout;
    std::atomic<bool> _demoAudio;
    std::atomic<double> _framesPerSecond;
    std::atomic<float> _audioLevel;

    // Render thread only.
    GLuint _framebuffer;
    GLuint _texture;
    int _targetWidth;
    int _targetHeight;
    float _brightness;
    float _gradeActive;
    float _fadeGrade;
    bool _hasPreset;

    std::mutex _gradeLock;
    float _palette[27];
    float _grade;
    int _gradeMode;
    std::string _failureMessage;
    bool _failed;
    double _demoTime;
    double _kickPhase;
    double _bassPhase;
    double _padPhase;
    uint32_t _noise;
}

+ (VJEngine *)shared {
    static VJEngine *engine;
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        engine = [[VJEngine alloc] init];
    });
    return engine;
}

- (instancetype)init {
    self = [super init];
    if (!self) {
        return nil;
    }
    _surfaces = [NSMutableArray array];
    _renderWidth = 1920;
    _renderHeight = 1080;
    _transitionSeconds = 2.0;
    _beatSensitivity = 1.0;
    _brightness = 1.0f;
    _noise = 0x9e3779b9u;

    _context = [[NSOpenGLContext alloc] initWithFormat:VJPixelFormat() shareContext:nil];
    if (_context == nil) {
        _errorMessage = @"Could not create an OpenGL 4.1 context.";
        return self;
    }
    CGLContextObj cgl = _context.CGLContextObj;
    CGLLockContext(cgl);
    [_context makeCurrentContext];
    _projectM = projectm_create_with_opengl_load_proc(VJLoadProc, nullptr);
    if (_projectM == nullptr) {
        _errorMessage = @"projectM failed to initialise with this OpenGL context.";
    } else {
        projectm_set_mesh_size(_projectM, 64, 48);
        projectm_set_fps(_projectM, 60);
        projectm_set_aspect_correction(_projectM, true);
        projectm_set_preset_locked(_projectM, true);
        projectm_set_preset_duration(_projectM, 1.0e6);
        projectm_set_hard_cut_enabled(_projectM, false);
        projectm_set_soft_cut_duration(_projectM, _transitionSeconds);
        projectm_set_beat_sensitivity(_projectM, (float)_beatSensitivity);
        projectm_set_window_size(_projectM, (size_t)_renderWidth, (size_t)_renderHeight);
        projectm_set_preset_switch_failed_event_callback(_projectM, VJPresetFailed, (__bridge void *)self);
    }
    [NSOpenGLContext clearCurrentContext];
    CGLUnlockContext(cgl);
    return self;
}

#pragma mark Properties

- (NSOpenGLContext *)context { return _context; }
- (NSString *)errorMessage { return _errorMessage; }

- (NSInteger)renderWidth { return _renderWidth; }
- (void)setRenderWidth:(NSInteger)value { _renderWidth = (int)MAX(16, value); }
- (NSInteger)renderHeight { return _renderHeight; }
- (void)setRenderHeight:(NSInteger)value { _renderHeight = (int)MAX(16, value); }
- (double)transitionSeconds { return _transitionSeconds; }
- (void)setTransitionSeconds:(double)value { _transitionSeconds = MAX(0.0, value); }
- (double)beatSensitivity { return _beatSensitivity; }
- (void)setBeatSensitivity:(double)value { _beatSensitivity = MIN(5.0, MAX(0.0, value)); }
- (BOOL)blackout { return _blackout; }
- (void)setBlackout:(BOOL)value { _blackout = value; }
- (BOOL)demoAudio { return _demoAudio; }
- (void)setDemoAudio:(BOOL)value { _demoAudio = value; }
- (double)framesPerSecond { return _framesPerSecond; }
- (float)audioLevel { return _audioLevel; }

#pragma mark Commands

- (void)setTextureSearchPaths:(NSArray<NSString *> *)paths {
    std::lock_guard<std::mutex> guard(_lock);
    _pendingTexturePaths = [paths copy];
}

- (void)setPalette:(const float *)rgb27 amount:(double)amount mode:(NSInteger)mode {
    std::lock_guard<std::mutex> guard(_gradeLock);
    if (rgb27 != nullptr) {
        std::copy(rgb27, rgb27 + 27, _palette);
    }
    _grade = rgb27 != nullptr ? (float)MIN(1.0, MAX(0.0, amount)) : 0.0f;
    _gradeMode = mode == 1 ? 1 : 0;
}

- (void)loadPresetAtPath:(NSString *)path {
    std::lock_guard<std::mutex> guard(_lock);
    _pendingPreset = [path copy];
}

- (void)pushInterleavedStereo:(const float *)samples frames:(NSUInteger)frames {
    if (samples == nullptr || frames == 0) {
        return;
    }
    std::lock_guard<std::mutex> guard(_lock);
    _pcm.insert(_pcm.end(), samples, samples + frames * 2);
    if (_pcm.size() > kMaxQueuedFrames * 2) {
        _pcm.erase(_pcm.begin(), _pcm.end() - kMaxQueuedFrames * 2);
    }
}

- (void)addSurface:(VJSurfaceView *)surface {
    std::lock_guard<std::mutex> guard(_lock);
    if (![_surfaces containsObject:surface]) {
        [_surfaces addObject:surface];
    }
}

- (void)removeSurface:(VJSurfaceView *)surface {
    std::lock_guard<std::mutex> guard(_lock);
    [_surfaces removeObject:surface];
}

- (void)start {
    if (_projectM == nullptr || _running.exchange(true)) {
        return;
    }
    _thread = [[NSThread alloc] initWithTarget:self selector:@selector(renderLoop) object:nil];
    _thread.name = @"V1Z render";
    _thread.qualityOfService = NSQualityOfServiceUserInteractive;
    [_thread start];
}

- (void)noteFailure:(const char *)message {
    _failed = true;
    _failureMessage = message != nullptr ? message : "unknown error";
}

#pragma mark Render thread

- (void)renderLoop {
    const double frame = 1.0 / 60.0;
    double start = VJNow();
    double last = start;
    double windowStart = start;
    int frames = 0;
    while (_running) {
        @autoreleasepool {
            double now = VJNow();
            double dt = MIN(MAX(now - last, 0.0), 0.1);
            last = now;
            BOOL vsynced = [self tickAtTime:now - start delta:dt];
            frames++;
            double after = VJNow();
            if (after - windowStart >= 0.5) {
                _framesPerSecond = frames / (after - windowStart);
                frames = 0;
                windowStart = after;
            }
            // A vsynced output paces the loop by blocking in flushBuffer. When
            // there is none, or the output is hidden and stops blocking, sleep
            // to a 60 Hz budget instead.
            double elapsed = after - now;
            if (!vsynced || elapsed < frame * 0.4) {
                double remaining = frame - elapsed;
                if (remaining > 0) {
                    usleep((useconds_t)(remaining * 1.0e6));
                }
            }
        }
    }
}

- (void)ensureTargetWidth:(int)width height:(int)height {
    if (_framebuffer != 0 && width == _targetWidth && height == _targetHeight) {
        return;
    }
    if (_framebuffer == 0) {
        glGenFramebuffers(1, &_framebuffer);
        glGenTextures(1, &_texture);
    }
    glBindTexture(GL_TEXTURE_2D, _texture);
    glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA8, width, height, 0, GL_RGBA, GL_UNSIGNED_BYTE, nullptr);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
    glBindTexture(GL_TEXTURE_2D, 0);
    glBindFramebuffer(GL_FRAMEBUFFER, _framebuffer);
    glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, _texture, 0);
    glBindFramebuffer(GL_FRAMEBUFFER, 0);
    _targetWidth = width;
    _targetHeight = height;
    projectm_set_window_size(_projectM, (size_t)width, (size_t)height);
}

- (BOOL)tickAtTime:(double)time delta:(double)dt {
    NSString *preset = nil;
    NSArray<NSString *> *texturePaths = nil;
    NSArray<VJSurfaceView *> *surfaces = nil;
    std::vector<float> pcm;
    {
        std::lock_guard<std::mutex> guard(_lock);
        preset = _pendingPreset;
        _pendingPreset = nil;
        texturePaths = _pendingTexturePaths;
        _pendingTexturePaths = nil;
        surfaces = [_surfaces copy];
        pcm.swap(_pcm);
    }

    int width = _renderWidth;
    int height = _renderHeight;
    double transition = _transitionSeconds;

    CGLContextObj cgl = _context.CGLContextObj;
    CGLLockContext(cgl);
    [_context makeCurrentContext];
    [self ensureTargetWidth:width height:height];
    projectm_set_soft_cut_duration(_projectM, transition);
    projectm_set_beat_sensitivity(_projectM, (float)_beatSensitivity.load());

    if (texturePaths != nil) {
        std::vector<std::string> storage;
        for (NSString *path in texturePaths) {
            storage.emplace_back(path.fileSystemRepresentation);
        }
        std::vector<const char *> pointers;
        for (const auto &path : storage) {
            pointers.push_back(path.c_str());
        }
        projectm_set_texture_search_paths(_projectM, pointers.data(), pointers.size());
    }

    if (preset != nil) {
        _failed = false;
        _failureMessage.clear();
        bool smooth = _hasPreset && transition > 0.01;
        double begin = VJNow();
        projectm_load_preset_file(_projectM, preset.fileSystemRepresentation, smooth);
        double milliseconds = (VJNow() - begin) * 1000.0;
        bool failed = _failed;
        NSString *message = [NSString stringWithUTF8String:_failureMessage.c_str()] ?: @"";
        if (!failed) {
            _hasPreset = true;
        }
        dispatch_async(dispatch_get_main_queue(), ^{
            if (failed) {
                if (self.presetFailed) self.presetFailed(preset, message);
            } else {
                if (self.presetLoaded) self.presetLoaded(preset, milliseconds);
            }
        });
    }

    if (_demoAudio) {
        [self synthesize:dt into:pcm];
    }
    if (!pcm.empty()) {
        double sum = 0;
        for (float sample : pcm) {
            sum += (double)sample * sample;
        }
        _audioLevel = (float)std::sqrt(sum / (double)pcm.size());
        size_t total = pcm.size() / 2;
        size_t chunk = MAX((size_t)1, (size_t)projectm_pcm_get_max_samples());
        for (size_t offset = 0; offset < total; offset += chunk) {
            size_t count = MIN(chunk, total - offset);
            projectm_pcm_add_float(_projectM, pcm.data() + offset * 2, (unsigned int)count, PROJECTM_STEREO);
        }
    } else {
        _audioLevel = _audioLevel * 0.85f;
    }

    projectm_set_frame_time(_projectM, time);
    glBindFramebuffer(GL_FRAMEBUFFER, _framebuffer);
    glViewport(0, 0, width, height);
    glClearColor(0, 0, 0, 1);
    glClear(GL_COLOR_BUFFER_BIT);
    projectm_opengl_render_frame_fbo(_projectM, _framebuffer);
    glBindFramebuffer(GL_FRAMEBUFFER, 0);
    glFlush();
    CGLUnlockContext(cgl);

    float target = _blackout ? 0.0f : 1.0f;
    float step = (float)(dt / 0.35);
    if (_brightness < target) {
        _brightness = MIN(target, _brightness + step);
    } else if (_brightness > target) {
        _brightness = MAX(target, _brightness - step);
    }

    float palette[27];
    float grade;
    int gradeMode;
    {
        std::lock_guard<std::mutex> guard(_gradeLock);
        std::copy(_palette, _palette + 27, palette);
        grade = _grade;
        gradeMode = _gradeMode;
    }
    float gradeTarget = grade > 0.001f ? 1.0f : 0.0f;
    float gradeStep = (float)(dt / 1.5);
    _gradeActive = gradeTarget > _gradeActive ? MIN(gradeTarget, _gradeActive + gradeStep) : MAX(gradeTarget, _gradeActive - gradeStep);
    if (grade > 0.001f) {
        _fadeGrade = grade;
    }

    BOOL vsynced = NO;
    for (VJSurfaceView *surface in surfaces) {
        [surface presentTexture:_texture width:width height:height brightness:_brightness
                        palette:palette grade:_fadeGrade * _gradeActive mode:gradeMode];
        if (surface.vsync && [surface isPresenting]) {
            vsynced = YES;
        }
    }
    return vsynced;
}

// A 120 BPM kick, bass, hats and pad so presets move without an audio input.
- (void)synthesize:(double)dt into:(std::vector<float> &)pcm {
    int frames = (int)MIN(4096.0, std::round(dt * kSampleRate));
    const double twoPi = 2.0 * M_PI;
    for (int i = 0; i < frames; i++) {
        double t = _demoTime;
        double beat = std::fmod(t, 0.5);
        double eighth = std::fmod(t, 0.25);
        int bar = (int)(t / 2.0) % 4;
        static const double roots[4] = {55.0, 55.0, 65.41, 49.0};

        double kickFrequency = 45.0 + 140.0 * std::exp(-beat * 35.0);
        _kickPhase = std::fmod(_kickPhase + twoPi * kickFrequency / kSampleRate, twoPi);
        double kick = std::sin(_kickPhase) * std::exp(-beat * 7.0);

        _bassPhase = std::fmod(_bassPhase + twoPi * roots[bar] / kSampleRate, twoPi);
        double duck = 1.0 - std::exp(-beat * 9.0);
        double bass = (std::sin(_bassPhase) + 0.35 * std::sin(_bassPhase * 2.0)) * 0.35 * duck;

        _padPhase = std::fmod(_padPhase + twoPi * roots[bar] * 4.0 / kSampleRate, twoPi);
        double pad = (std::sin(_padPhase) + std::sin(_padPhase * 1.5)) * 0.08 * (0.6 + 0.4 * std::sin(t * 0.7));

        _noise ^= _noise << 13;
        _noise ^= _noise >> 17;
        _noise ^= _noise << 5;
        double noise = ((double)(_noise & 0xffff) / 32767.5) - 1.0;
        double hat = noise * std::exp(-eighth * 70.0) * (beat >= 0.25 ? 0.3 : 0.12);

        double mono = (kick * 0.9 + bass + pad) * 0.7;
        pcm.push_back((float)(mono + hat * 0.8));
        pcm.push_back((float)(mono + hat * 1.2));
        _demoTime += 1.0 / kSampleRate;
    }
}

@end

static void VJPresetFailed(const char *filename, const char *message, void *userData) {
    (void)filename;
    [(__bridge VJEngine *)userData noteFailure:message];
}
