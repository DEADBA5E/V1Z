#include "dxcontext.h"
#include "md2host.h"
#include "utility.h"

static void bindD3DX() {
    pCreateFontW = D3DXCreateFontW;
    pMatrixMultiply = D3DXMatrixMultiply;
    pMatrixTranslation = D3DXMatrixTranslation;
    pMatrixScaling = D3DXMatrixScaling;
    pMatrixRotationX = D3DXMatrixRotationX;
    pMatrixRotationY = D3DXMatrixRotationY;
    pMatrixRotationZ = D3DXMatrixRotationZ;
    pCreateTextureFromFileExW = D3DXCreateTextureFromFileExW;
    pMatrixOrthoLH = D3DXMatrixOrthoLH;
    pCompileShader = D3DXCompileShader;
    pMatrixLookAtLH = D3DXMatrixLookAtLH;
    pCreateTexture = D3DXCreateTexture;
}

static LPDIRECT3DDEVICE9 hostDevice;
static D3DPRESENT_PARAMETERS hostParameters;
static HWND hostWindow;
static DXContext *hostContext;

void md2_set_host_device(LPDIRECT3DDEVICE9 device, const D3DPRESENT_PARAMETERS *pp, HWND window) {
    hostDevice = device;
    hostParameters = *pp;
    hostWindow = window;
}

DXContext::DXContext(HWND hWndWinamp, HINSTANCE hInstance, LPCWSTR, LPCSTR, WNDPROC, LONG_PTR uWindowLong, int minimize_winamp, wchar_t *szIniFile) {
    hostContext = this;
    m_classAtom = 0;
    m_szWindowCaption[0] = 0;
    m_hwnd = hostWindow;
    m_lpD3D = nullptr;
    m_lpDevice = nullptr;
    m_hmod_d3d9 = nullptr;
    m_hmod_d3dx9 = nullptr;
    m_zFormat = D3DFMT_UNKNOWN;
    for (int i = 0; i < MAX_DXC_ADAPTERS; i++)
        m_orig_windowed_mode_format[i] = D3DFMT_UNKNOWN;
    m_ordinal_adapter = D3DADAPTER_DEFAULT;
    m_ignore_wm_destroy = 0;
    m_hwnd_winamp = hWndWinamp;
    m_minimize_winamp = minimize_winamp;
    m_winamp_minimized = 0;
    m_truly_exiting = 0;
    m_bpp = 0;
    m_frame_delay = 0;
    lstrcpynW(m_szIniFile, szIniFile, MAX_PATH);
    memset(&myWindowState, 0, sizeof(myWindowState));
    m_szDriver[0] = 0;
    m_szDesc[0] = 0;
    m_hInstance = hInstance;
    m_uWindowLong = uWindowLong;
    m_ready = FALSE;
    m_lastErr = hostDevice ? S_OK : DXC_ERR_CREATEDEV_NOT_AVAIL;
}

DXContext::~DXContext() {
    Internal_CleanUp();
}

void DXContext::Internal_CleanUp() {
    m_ready = FALSE;
    m_lpDevice = nullptr;
}

BOOL DXContext::Internal_Init(DXCONTEXT_PARAMS *pParams, BOOL) {
    memcpy(&m_current_mode, pParams, sizeof(DXCONTEXT_PARAMS));
    bindD3DX();
    m_lpDevice = hostDevice;
    m_d3dpp = hostParameters;
    m_lpDevice->GetDirect3D(&m_lpD3D);
    if (m_lpD3D)
        m_lpD3D->Release();
    memset(&m_caps, 0, sizeof(m_caps));
    m_lpDevice->GetDeviceCaps(&m_caps);
    m_bpp = 32;
    m_zFormat = m_d3dpp.AutoDepthStencilFormat;
    m_multisamp = m_d3dpp.MultiSampleType;
    m_client_width = m_REAL_client_width = m_window_width = m_d3dpp.BackBufferWidth;
    m_client_height = m_REAL_client_height = m_window_height = m_d3dpp.BackBufferHeight;
    m_fake_fs_covers_all = 0;
    SetRect(&m_monitor_rect, 0, 0, m_client_width, m_client_height);
    m_monitor_rect_orig = m_monitor_work_rect = m_monitor_work_rect_orig = m_all_monitors_rect = m_monitor_rect;
    SetViewport();
    m_ready = TRUE;
    return TRUE;
}

BOOL DXContext::StartOrRestartDevice(DXCONTEXT_PARAMS *pParams) {
    if (!hostDevice)
        return FALSE;
    m_ready = FALSE;
    return Internal_Init(pParams, TRUE);
}

bool md2_resize_host(const D3DPRESENT_PARAMETERS *pp) {
    hostParameters = *pp;
    DXCONTEXT_PARAMS mode = hostContext->m_current_mode;
    return hostContext->StartOrRestartDevice(&mode);
}

BOOL DXContext::OnUserResizeWindow(RECT *, RECT *) {
    return m_ready;
}

void DXContext::SetViewport() {
    D3DVIEWPORT9 v = {0, 0, static_cast<DWORD>(m_client_width), static_cast<DWORD>(m_client_height), 0.0f, 1.0f};
    m_lpDevice->SetViewport(&v);
}

void DXContext::UpdateMonitorWorkRect() {}

void DXContext::SaveWindow() {}
