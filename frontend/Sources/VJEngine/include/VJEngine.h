#import <AppKit/AppKit.h>

NS_ASSUME_NONNULL_BEGIN

/// A view that shows the engine's current frame. Any number of surfaces can be
/// attached (control-window preview, projector output); they all show the same
/// frame, which projectM renders once per tick into a shared texture.
@interface VJSurfaceView : NSOpenGLView

/// Wait for the display's vertical blank when presenting. Use it on the output
/// surface only: it paces the render loop to that display's refresh rate.
@property (nonatomic) BOOL vsync;

/// Hide the mouse pointer while it is over the surface.
@property (nonatomic) BOOL hidesCursor;

- (instancetype)initWithVsync:(BOOL)vsync;

@end

/// Wraps one projectM instance and a dedicated render thread.
/// All methods may be called from the main thread.
@interface VJEngine : NSObject

@property (class, nonatomic, readonly) VJEngine *shared;

/// nil when projectM initialised; otherwise why it did not.
@property (nonatomic, readonly, copy, nullable) NSString *errorMessage;

/// Size of the frame projectM renders. Surfaces scale it to fit.
@property (nonatomic) NSInteger renderWidth;
@property (nonatomic) NSInteger renderHeight;

/// Blend time between presets in seconds. 0 cuts immediately.
@property (nonatomic) double transitionSeconds;

/// projectM beat sensitivity, 0 to 5 (1 is the default).
@property (nonatomic) double beatSensitivity;

/// Fade every surface to black.
@property (nonatomic) BOOL blackout;

/// Feed a generated 120 BPM beat instead of pushed audio.
@property (nonatomic) BOOL demoAudio;

/// Measured render rate and the RMS level of the most recent audio.
@property (nonatomic, readonly) double framesPerSecond;
@property (nonatomic, readonly) float audioLevel;

/// Called on the main queue after a preset finishes loading (or fails).
@property (nonatomic, copy, nullable) void (^presetLoaded)(NSString *path, double milliseconds);
@property (nonatomic, copy, nullable) void (^presetFailed)(NSString *path, NSString *message);

/// Start the render thread. Safe to call more than once.
- (void)start;

/// Grade frames toward a nine-colour palette the way the projector does.
/// rgb27 holds nine RGB colours in 0...1; NULL fades the grade out.
/// mode 0 grades by brightness, 1 keeps nearby hues.
- (void)setPalette:(const float *_Nullable)rgb27 amount:(double)amount mode:(NSInteger)mode;

- (void)setTextureSearchPaths:(NSArray<NSString *> *)paths;

/// Queue a preset. If several are queued before the render thread gets to
/// them, only the newest one loads.
- (void)loadPresetAtPath:(NSString *)path;

/// Push interleaved stereo float samples from any thread.
- (void)pushInterleavedStereo:(const float *)samples frames:(NSUInteger)frames;

@end

NS_ASSUME_NONNULL_END
