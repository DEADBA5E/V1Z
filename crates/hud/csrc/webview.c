#include <wpe/webkit.h>
#include <wpe/wpe-platform.h>
#include <drm_fourcc.h>
#include <epoxy/egl.h>
#include <fcntl.h>
#include <gbm.h>
#include <stdint.h>
#include <string.h>
#include <unistd.h>

typedef struct {
    void *id;
    int fd;
    uint32_t fourcc;
    uint64_t modifier;
    uint32_t stride;
    uint32_t offset;
    uint32_t width;
    uint32_t height;
    uint32_t n_planes;
    int is_shm;
    const uint8_t *shm_data;
    uint32_t shm_stride;
} HudFrame;

typedef void (*hud_frame_cb)(void *ud, const HudFrame *frame);
typedef void (*hud_event_cb)(void *ud, int kind, const char *text);

static hud_frame_cb g_frame_cb;
static hud_event_cb g_event_cb;
static void *g_ud;
static GMainLoop *g_loop;
static GMainContext *g_ctx;
static WebKitWebView *g_web_view;
static WPEView *g_view;
static int g_width = 1920, g_height = 1080;
static double g_scale = 1.0;
static uint32_t g_fourcc = DRM_FORMAT_ARGB8888;
static uint64_t *g_modifiers;
static guint g_n_modifiers;
static char g_render_node[64] = "/dev/dri/renderD128";
static char g_primary_node[64] = "/dev/dri/card0";

#define HUD_TYPE_DISPLAY (hud_display_get_type())
G_DECLARE_FINAL_TYPE(HudDisplay, hud_display, HUD, DISPLAY, WPEDisplay)
struct _HudDisplay {
    WPEDisplay parent;
    WPEDRMDevice *drm;
    int gbm_fd;
    struct gbm_device *gbm;
};
G_DEFINE_FINAL_TYPE(HudDisplay, hud_display, WPE_TYPE_DISPLAY)

#define HUD_TYPE_VIEW (hud_view_get_type())
G_DECLARE_FINAL_TYPE(HudView, hud_view, HUD, VIEW, WPEView)
struct _HudView {
    WPEView parent;
};
G_DEFINE_FINAL_TYPE(HudView, hud_view, WPE_TYPE_VIEW)

#define HUD_TYPE_TOPLEVEL (hud_toplevel_get_type())
G_DECLARE_FINAL_TYPE(HudToplevel, hud_toplevel, HUD, TOPLEVEL, WPEToplevel)
struct _HudToplevel {
    WPEToplevel parent;
};
G_DEFINE_FINAL_TYPE(HudToplevel, hud_toplevel, WPE_TYPE_TOPLEVEL)

static gboolean hud_toplevel_resize(WPEToplevel *toplevel, int width, int height)
{
    wpe_toplevel_resized(toplevel, width, height);
    return TRUE;
}

static void hud_toplevel_constructed(GObject *object)
{
    G_OBJECT_CLASS(hud_toplevel_parent_class)->constructed(object);
    wpe_toplevel_resized(WPE_TOPLEVEL(object), g_width, g_height);
    wpe_toplevel_scale_changed(WPE_TOPLEVEL(object), g_scale);
    wpe_toplevel_state_changed(WPE_TOPLEVEL(object), WPE_TOPLEVEL_STATE_ACTIVE | WPE_TOPLEVEL_STATE_FULLSCREEN);
}

static void hud_toplevel_class_init(HudToplevelClass *klass)
{
    G_OBJECT_CLASS(klass)->constructed = hud_toplevel_constructed;
    WPE_TOPLEVEL_CLASS(klass)->resize = hud_toplevel_resize;
}

static void hud_toplevel_init(HudToplevel *self) { (void)self; }

static void on_toplevel_changed(WPEView *view, GParamSpec *pspec, gpointer data)
{
    (void)pspec;
    (void)data;
    if (!wpe_view_get_toplevel(view))
        return;
    wpe_view_resized(view, g_width, g_height);
    wpe_view_map(view);
    wpe_view_focus_in(view);
}

static gboolean hud_view_render_buffer(WPEView *view, WPEBuffer *buffer, const WPERectangle *damage, guint n_damage, GError **error)
{
    (void)view;
    (void)damage;
    (void)n_damage;
    (void)error;
    HudFrame f;
    memset(&f, 0, sizeof f);
    f.id = g_object_ref(buffer);
    f.width = wpe_buffer_get_width(buffer);
    f.height = wpe_buffer_get_height(buffer);
    f.fd = -1;
    if (WPE_IS_BUFFER_DMA_BUF(buffer)) {
        WPEBufferDMABuf *d = WPE_BUFFER_DMA_BUF(buffer);
        f.fd = wpe_buffer_dma_buf_get_fd(d, 0);
        f.fourcc = wpe_buffer_dma_buf_get_format(d);
        f.modifier = wpe_buffer_dma_buf_get_modifier(d);
        f.stride = wpe_buffer_dma_buf_get_stride(d, 0);
        f.offset = wpe_buffer_dma_buf_get_offset(d, 0);
        f.n_planes = wpe_buffer_dma_buf_get_n_planes(d);
        g_frame_cb(g_ud, &f);
    } else if (WPE_IS_BUFFER_SHM(buffer)) {
        WPEBufferSHM *s = WPE_BUFFER_SHM(buffer);
        gsize size;
        f.is_shm = 1;
        f.shm_data = g_bytes_get_data(wpe_buffer_shm_get_data(s), &size);
        f.shm_stride = wpe_buffer_shm_get_stride(s);
        f.fourcc = DRM_FORMAT_ARGB8888;
        g_frame_cb(g_ud, &f);
    } else {
        g_object_unref(buffer);
        return FALSE;
    }
    return TRUE;
}

static void hud_view_buffers_changed(WPEView *view, WPEBuffer **buffers, guint n)
{
    (void)view;
    (void)buffers;
    char msg[64];
    snprintf(msg, sizeof msg, "%u", n);
    g_event_cb(g_ud, 1, msg);
}

static void hud_view_constructed(GObject *object)
{
    G_OBJECT_CLASS(hud_view_parent_class)->constructed(object);
    g_signal_connect(object, "notify::toplevel", G_CALLBACK(on_toplevel_changed), NULL);
}

static void hud_view_class_init(HudViewClass *klass)
{
    G_OBJECT_CLASS(klass)->constructed = hud_view_constructed;
    WPE_VIEW_CLASS(klass)->render_buffer = hud_view_render_buffer;
    WPE_VIEW_CLASS(klass)->buffers_changed = hud_view_buffers_changed;
}

static void hud_view_init(HudView *self) { (void)self; }

static gboolean hud_display_connect(WPEDisplay *display, GError **error)
{
    (void)error;
    HudDisplay *self = HUD_DISPLAY(display);
    self->drm = wpe_drm_device_new(g_primary_node, g_render_node);
    return TRUE;
}

static WPEView *hud_display_create_view(WPEDisplay *display)
{
    WPEView *view = WPE_VIEW(g_object_new(HUD_TYPE_VIEW, "display", display, NULL));
    return view;
}

static WPEToplevel *hud_display_create_toplevel(WPEDisplay *display, guint max_views)
{
    (void)max_views;
    return WPE_TOPLEVEL(g_object_new(HUD_TYPE_TOPLEVEL, "display", display, NULL));
}

static gpointer hud_display_get_egl_display(WPEDisplay *display, GError **error)
{
    HudDisplay *self = HUD_DISPLAY(display);
    self->gbm_fd = open(g_render_node, O_RDWR | O_CLOEXEC);
    if (self->gbm_fd < 0) {
        g_set_error_literal(error, WPE_EGL_ERROR, WPE_EGL_ERROR_NOT_AVAILABLE, "open render node failed");
        return NULL;
    }
    self->gbm = gbm_create_device(self->gbm_fd);
    EGLDisplay d = eglGetPlatformDisplayEXT(EGL_PLATFORM_GBM_KHR, self->gbm, NULL);
    if (d == EGL_NO_DISPLAY) {
        g_set_error_literal(error, WPE_EGL_ERROR, WPE_EGL_ERROR_NOT_AVAILABLE, "no GBM EGL display");
        return NULL;
    }
    return d;
}

static WPEDRMDevice *hud_display_get_drm_device(WPEDisplay *display)
{
    return HUD_DISPLAY(display)->drm;
}

static WPEBufferFormats *hud_display_get_preferred_buffer_formats(WPEDisplay *display)
{
    HudDisplay *self = HUD_DISPLAY(display);
    if (!g_n_modifiers)
        return NULL;
    WPEBufferFormatsBuilder *b = wpe_buffer_formats_builder_new(self->drm);
    wpe_buffer_formats_builder_append_group(b, NULL, WPE_BUFFER_FORMAT_USAGE_RENDERING);
    for (guint i = 0; i < g_n_modifiers; i++)
        wpe_buffer_formats_builder_append_format(b, g_fourcc, g_modifiers[i]);
    WPEBufferFormats *formats = wpe_buffer_formats_builder_end(b);
    wpe_buffer_formats_builder_unref(b);
    return formats;
}

static void hud_display_class_init(HudDisplayClass *klass)
{
    WPEDisplayClass *dc = WPE_DISPLAY_CLASS(klass);
    dc->connect = hud_display_connect;
    dc->create_view = hud_display_create_view;
    dc->create_toplevel = hud_display_create_toplevel;
    dc->get_egl_display = hud_display_get_egl_display;
    dc->get_drm_device = hud_display_get_drm_device;
    dc->get_preferred_buffer_formats = hud_display_get_preferred_buffer_formats;
}

static void hud_display_init(HudDisplay *self) { self->gbm_fd = -1; }

static void on_load_changed(WebKitWebView *v, WebKitLoadEvent ev, gpointer data)
{
    (void)v;
    (void)data;
    if (ev == WEBKIT_LOAD_FINISHED)
        g_event_cb(g_ud, 2, webkit_web_view_get_uri(v));
}

static void on_console(WebKitUserContentManager *m, JSCValue *value, gpointer data)
{
    (void)m;
    (void)data;
    char *s = jsc_value_to_string(value);
    g_event_cb(g_ud, 3, s);
    g_free(s);
}

static gboolean on_web_process_terminated(WebKitWebView *v, WebKitWebProcessTerminationReason r, gpointer data)
{
    (void)data;
    char msg[32];
    snprintf(msg, sizeof msg, "%d", r);
    g_event_cb(g_ud, 4, msg);
    webkit_web_view_reload(v);
    return TRUE;
}

void webview_set_formats(uint32_t fourcc, const uint64_t *mods, unsigned n)
{
    g_fourcc = fourcc;
    g_free(g_modifiers);
    g_modifiers = g_memdup2(mods, n * sizeof(uint64_t));
    g_n_modifiers = n;
}

int webview_run(const char *url, int width, int height, double scale, hud_frame_cb frame_cb, hud_event_cb event_cb, void *ud)
{
    g_width = width;
    g_height = height;
    g_scale = scale;
    g_frame_cb = frame_cb;
    g_event_cb = event_cb;
    g_ud = ud;
    g_ctx = g_main_context_default();
    g_loop = g_main_loop_new(g_ctx, FALSE);

    WPEDisplay *display = WPE_DISPLAY(g_object_new(HUD_TYPE_DISPLAY, NULL));
    GError *err = NULL;
    if (!wpe_display_connect(display, &err)) {
        g_printerr("display connect: %s\n", err->message);
        return 1;
    }

    WebKitUserContentManager *ucm = webkit_user_content_manager_new();
    webkit_user_content_manager_register_script_message_handler(ucm, "hud", NULL);
    g_signal_connect(ucm, "script-message-received::hud", G_CALLBACK(on_console), NULL);

    WebKitSettings *settings = webkit_settings_new_with_settings(
        "enable-developer-extras", FALSE,
        "enable-write-console-messages-to-stdout", TRUE,
        NULL);

    g_web_view = WEBKIT_WEB_VIEW(g_object_new(WEBKIT_TYPE_WEB_VIEW,
        "display", display,
        "settings", settings,
        "user-content-manager", ucm,
        NULL));
    WebKitColor transparent = { 0, 0, 0, 0 };
    webkit_web_view_set_background_color(g_web_view, &transparent);
    g_signal_connect(g_web_view, "load-changed", G_CALLBACK(on_load_changed), NULL);
    g_signal_connect(g_web_view, "web-process-terminated", G_CALLBACK(on_web_process_terminated), NULL);
    g_view = webkit_web_view_get_wpe_view(g_web_view);
    if (!wpe_view_get_toplevel(g_view)) {
        WPEToplevel *tl = wpe_display_create_toplevel(display, 1);
        wpe_view_set_toplevel(g_view, tl);
    }
    webkit_web_view_load_uri(g_web_view, url);
    g_event_cb(g_ud, 0, "started");
    g_main_loop_run(g_loop);
    return 0;
}

typedef struct {
    int op;
    void *id;
    char *text;
    unsigned keyval;
    unsigned keycode;
    int pressed;
    double x, y;
} HudCmd;

static gboolean run_cmd(gpointer data)
{
    HudCmd *c = data;
    switch (c->op) {
    case 0:
        wpe_view_buffer_rendered(g_view, WPE_BUFFER(c->id));
        break;
    case 1:
        wpe_view_buffer_released(g_view, WPE_BUFFER(c->id));
        g_object_unref(c->id);
        break;
    case 2:
        webkit_web_view_evaluate_javascript(g_web_view, c->text, -1, NULL, NULL, NULL, NULL, NULL);
        break;
    case 3: {
        WPEEvent *ev = wpe_event_keyboard_new(c->pressed ? WPE_EVENT_KEYBOARD_KEY_DOWN : WPE_EVENT_KEYBOARD_KEY_UP,
            g_view, WPE_INPUT_SOURCE_KEYBOARD, (guint32)(g_get_monotonic_time() / 1000), 0, c->keycode, c->keyval);
        wpe_view_event(g_view, ev);
        wpe_event_unref(ev);
        break;
    }
    case 4: {
        WPEEventType t = c->pressed == 2 ? WPE_EVENT_POINTER_MOVE : (c->pressed ? WPE_EVENT_POINTER_DOWN : WPE_EVENT_POINTER_UP);
        WPEEvent *ev;
        if (t == WPE_EVENT_POINTER_MOVE)
            ev = wpe_event_pointer_move_new(t, g_view, WPE_INPUT_SOURCE_MOUSE, (guint32)(g_get_monotonic_time() / 1000), 0, c->x, c->y, 0, 0);
        else
            ev = wpe_event_pointer_button_new(t, g_view, WPE_INPUT_SOURCE_MOUSE, (guint32)(g_get_monotonic_time() / 1000),
                c->pressed ? WPE_MODIFIER_POINTER_BUTTON1 : 0, 1, c->x, c->y, c->pressed ? 1 : 0);
        wpe_view_event(g_view, ev);
        wpe_event_unref(ev);
        break;
    }
    case 5:
        g_main_loop_quit(g_loop);
        break;
    }
    g_free(c->text);
    g_free(c);
    return G_SOURCE_REMOVE;
}

static void post(HudCmd *c)
{
    g_main_context_invoke(g_ctx, run_cmd, c);
}

void webview_frame_done(void *id)
{
    HudCmd *c = g_new0(HudCmd, 1);
    c->op = 0;
    c->id = id;
    post(c);
}

void webview_release(void *id)
{
    HudCmd *c = g_new0(HudCmd, 1);
    c->op = 1;
    c->id = id;
    post(c);
}

void webview_eval(const char *js)
{
    HudCmd *c = g_new0(HudCmd, 1);
    c->op = 2;
    c->text = g_strdup(js);
    post(c);
}

void webview_key(unsigned keyval, unsigned keycode, int pressed)
{
    HudCmd *c = g_new0(HudCmd, 1);
    c->op = 3;
    c->keyval = keyval;
    c->keycode = keycode;
    c->pressed = pressed;
    post(c);
}

void webview_pointer(double x, double y, int state)
{
    HudCmd *c = g_new0(HudCmd, 1);
    c->op = 4;
    c->x = x;
    c->y = y;
    c->pressed = state;
    post(c);
}

void webview_quit(void)
{
    HudCmd *c = g_new0(HudCmd, 1);
    c->op = 5;
    post(c);
}
