#include "device.h"

#include <cstring>

static std::map<std::string, std::map<std::string, long>> notes;

void d3d9_note(const std::string &category, const std::string &key, long count) {
    notes[category][key] += count;
}

const std::map<std::string, std::map<std::string, long>> &d3d9_notes() {
    return notes;
}

void d3d9_unhandled(const char *method) {
    d3d9_note("unhandled", method);
}

static std::string num(long v) {
    return std::to_string(v);
}

UINT d3d9_bytes_per_pixel(D3DFORMAT format) {
    switch (format) {
    case D3DFMT_A32B32G32R32F:
        return 16;
    case D3DFMT_A16B16G16R16F:
    case D3DFMT_A16B16G16R16:
    case D3DFMT_G32R32F:
        return 8;
    case D3DFMT_R5G6B5:
    case D3DFMT_X1R5G5B5:
    case D3DFMT_A1R5G5B5:
    case D3DFMT_A4R4G4B4:
    case D3DFMT_L16:
    case D3DFMT_A8L8:
    case D3DFMT_R16F:
    case D3DFMT_D16:
        return 2;
    case D3DFMT_L8:
    case D3DFMT_A8:
    case D3DFMT_P8:
        return 1;
    default:
        return 4;
    }
}

UINT d3d9_vertex_size(DWORD fvf) {
    UINT size = 0;
    switch (fvf & D3DFVF_POSITION_MASK) {
    case D3DFVF_XYZ:
        size += 12;
        break;
    case D3DFVF_XYZRHW:
    case D3DFVF_XYZW:
        size += 16;
        break;
    }
    if (fvf & D3DFVF_NORMAL)
        size += 12;
    if (fvf & D3DFVF_PSIZE)
        size += 4;
    if (fvf & D3DFVF_DIFFUSE)
        size += 4;
    if (fvf & D3DFVF_SPECULAR)
        size += 4;
    UINT texCount = (fvf & D3DFVF_TEXCOUNT_MASK) >> D3DFVF_TEXCOUNT_SHIFT;
    for (UINT i = 0; i < texCount; i++) {
        UINT bits = (fvf >> (16 + i * 2)) & 3;
        size += bits == D3DFVF_TEXTUREFORMAT1 ? 4 : bits == D3DFVF_TEXTUREFORMAT3 ? 12 : bits == D3DFVF_TEXTUREFORMAT4 ? 16 : 8;
    }
    return size;
}

UINT d3d9_vertex_count(D3DPRIMITIVETYPE type, UINT primitives) {
    switch (type) {
    case D3DPT_POINTLIST:
        return primitives;
    case D3DPT_LINELIST:
        return primitives * 2;
    case D3DPT_LINESTRIP:
        return primitives + 1;
    case D3DPT_TRIANGLELIST:
        return primitives * 3;
    case D3DPT_TRIANGLESTRIP:
    case D3DPT_TRIANGLEFAN:
        return primitives + 2;
    default:
        return 0;
    }
}

Surface::Surface(Device *device, const D3DSURFACE_DESC &desc, Texture *container, UINT level)
    : device(device), desc(desc), container(container), level(level), pitch(desc.Width * d3d9_bytes_per_pixel(desc.Format)), id(device->nextId()) {}

Surface::~Surface() {
    if (backend)
        device->backend->textureReleased(id);
}

HRESULT Surface::GetDevice(IDirect3DDevice9 **out) {
    *out = device;
    device->AddRef();
    return D3D_OK;
}

HRESULT Surface::GetContainer(REFIID, void **out) {
    if (!container) {
        *out = nullptr;
        return E_NOINTERFACE;
    }
    container->AddRef();
    *out = static_cast<IDirect3DTexture9 *>(container);
    return D3D_OK;
}

HRESULT Surface::GetDesc(D3DSURFACE_DESC *out) {
    *out = desc;
    return D3D_OK;
}

HRESULT Surface::LockRect(D3DLOCKED_RECT *out, const RECT *rect, DWORD flags) {
    d3d9_note("lock", "surface pool=" + num(desc.Pool) + " fmt=" + num(desc.Format) + " usage=" + num(desc.Usage) + " flags=" + num(flags) + (rect ? " rect" : ""));
    if (bits.empty())
        bits.resize(size_t(pitch) * desc.Height);
    UINT bpp = d3d9_bytes_per_pixel(desc.Format);
    size_t offset = rect ? size_t(rect->top) * pitch + size_t(rect->left) * bpp : 0;
    out->pBits = bits.data() + offset;
    out->Pitch = INT(pitch);
    return D3D_OK;
}

HRESULT Surface::UnlockRect() {
    device->backend->unlocked(*device, this, 0);
    return D3D_OK;
}

Texture::Texture(Device *device, UINT width, UINT height, UINT levelCount, DWORD usage, D3DFORMAT format, D3DPOOL pool)
    : device(device), usage(usage), format(format), pool(pool), id(device->nextId()) {
    if (!levelCount) {
        levelCount = 1;
        for (UINT w = width, h = height; w > 1 || h > 1; w = w > 1 ? w / 2 : 1, h = h > 1 ? h / 2 : 1)
            levelCount++;
    }
    for (UINT i = 0; i < levelCount; i++) {
        D3DSURFACE_DESC desc = {};
        desc.Format = format;
        desc.Type = D3DRTYPE_SURFACE;
        desc.Usage = usage;
        desc.Pool = pool;
        desc.Width = width > (1u << i) ? width >> i : 1;
        desc.Height = height > (1u << i) ? height >> i : 1;
        levels.push_back(new Surface(device, desc, this, i));
    }
}

Texture::~Texture() {
    for (Surface *s : levels)
        s->Release();
    if (backend)
        device->backend->textureReleased(id);
}

HRESULT Texture::GetDevice(IDirect3DDevice9 **out) {
    *out = device;
    device->AddRef();
    return D3D_OK;
}

HRESULT Texture::GetLevelDesc(UINT level, D3DSURFACE_DESC *out) {
    if (level >= levels.size())
        return D3DERR_INVALIDCALL;
    *out = levels[level]->desc;
    return D3D_OK;
}

HRESULT Texture::GetSurfaceLevel(UINT level, IDirect3DSurface9 **out) {
    if (level >= levels.size())
        return D3DERR_INVALIDCALL;
    levels[level]->AddRef();
    *out = levels[level];
    return D3D_OK;
}

HRESULT Texture::LockRect(UINT level, D3DLOCKED_RECT *out, const RECT *rect, DWORD flags) {
    if (level >= levels.size())
        return D3DERR_INVALIDCALL;
    return levels[level]->LockRect(out, rect, flags);
}

HRESULT Texture::UnlockRect(UINT level) {
    if (level >= levels.size())
        return D3DERR_INVALIDCALL;
    return levels[level]->UnlockRect();
}

VolumeTexture::VolumeTexture(Device *device, UINT width, UINT height, UINT depth, UINT, DWORD usage, D3DFORMAT format, D3DPOOL pool)
    : device(device), id(device->nextId()) {
    desc = {};
    desc.Format = format;
    desc.Type = D3DRTYPE_VOLUME;
    desc.Usage = usage;
    desc.Pool = pool;
    desc.Width = width;
    desc.Height = height;
    desc.Depth = depth;
    bits.resize(size_t(width) * height * depth * d3d9_bytes_per_pixel(format));
}

VolumeTexture::~VolumeTexture() {
    if (backend)
        device->backend->textureReleased(id);
}

HRESULT VolumeTexture::GetDevice(IDirect3DDevice9 **out) {
    *out = device;
    device->AddRef();
    return D3D_OK;
}

HRESULT VolumeTexture::GetLevelDesc(UINT, D3DVOLUME_DESC *out) {
    *out = desc;
    return D3D_OK;
}

HRESULT VolumeTexture::LockBox(UINT, D3DLOCKED_BOX *out, const D3DBOX *box, DWORD flags) {
    d3d9_note("lock", "volume fmt=" + num(desc.Format) + " flags=" + num(flags) + (box ? " box" : ""));
    UINT bpp = d3d9_bytes_per_pixel(desc.Format);
    out->RowPitch = INT(desc.Width * bpp);
    out->SlicePitch = INT(desc.Width * desc.Height * bpp);
    out->pBits = bits.data();
    return D3D_OK;
}

HRESULT VolumeTexture::UnlockBox(UINT) {
    device->backend->unlockedVolume(*device, this);
    return D3D_OK;
}

VertexDeclaration::VertexDeclaration(Device *device, const D3DVERTEXELEMENT9 *e) : device(device) {
    for (; e->Stream != 0xFF; e++) {
        elements.push_back(*e);
        key += "s" + num(e->Stream) + "+" + num(e->Offset) + ":t" + num(e->Type) + ":u" + num(e->Usage) + "." + num(e->UsageIndex) + " ";
    }
}

HRESULT VertexDeclaration::GetDevice(IDirect3DDevice9 **out) {
    *out = device;
    device->AddRef();
    return D3D_OK;
}

HRESULT VertexDeclaration::GetDeclaration(D3DVERTEXELEMENT9 *out, UINT *count) {
    *count = UINT(elements.size() + 1);
    if (out) {
        memcpy(out, elements.data(), elements.size() * sizeof(D3DVERTEXELEMENT9));
        out[elements.size()] = D3DDECL_END();
    }
    return D3D_OK;
}

static uint64_t fnv(const void *data, size_t size) {
    uint64_t h = 1469598103934665603ull;
    for (size_t i = 0; i < size; i++)
        h = (h ^ static_cast<const uint8_t *>(data)[i]) * 1099511628211ull;
    return h;
}

static size_t shaderWords(const DWORD *code) {
    size_t n = 1;
    while (code[n] != 0x0000FFFF)
        n++;
    return n + 1;
}

template <typename Base>
Shader<Base>::Shader(Device *device, const DWORD *c) : device(device), code(c, c + shaderWords(c)), hash(fnv(code.data(), code.size() * 4)) {}

template <typename Base>
Shader<Base>::~Shader() {
    if (backend)
        device->backend->shaderReleased(backend);
}

template <typename Base>
HRESULT Shader<Base>::GetDevice(IDirect3DDevice9 **out) {
    *out = device;
    device->AddRef();
    return D3D_OK;
}

template <typename Base>
HRESULT Shader<Base>::GetFunction(void *out, UINT *size) {
    *size = UINT(code.size() * 4);
    if (out)
        memcpy(out, code.data(), code.size() * 4);
    return D3D_OK;
}

template class Shader<StubIDirect3DVertexShader9>;
template class Shader<StubIDirect3DPixelShader9>;

static void fillCaps(D3DCAPS9 *c) {
    memset(c, 0, sizeof(*c));
    c->DeviceType = D3DDEVTYPE_HAL;
    c->Caps2 = D3DCAPS2_CANAUTOGENMIPMAP | D3DCAPS2_DYNAMICTEXTURES | D3DCAPS2_FULLSCREENGAMMA;
    c->PresentationIntervals = D3DPRESENT_INTERVAL_IMMEDIATE | D3DPRESENT_INTERVAL_ONE;
    c->DevCaps = D3DDEVCAPS_HWTRANSFORMANDLIGHT | D3DDEVCAPS_PUREDEVICE | D3DDEVCAPS_HWRASTERIZATION | D3DDEVCAPS_DRAWPRIMTLVERTEX;
    c->PrimitiveMiscCaps = D3DPMISCCAPS_COLORWRITEENABLE | D3DPMISCCAPS_BLENDOP | D3DPMISCCAPS_SEPARATEALPHABLEND | D3DPMISCCAPS_CULLNONE |
                           D3DPMISCCAPS_CULLCW | D3DPMISCCAPS_CULLCCW;
    c->RasterCaps = D3DPRASTERCAPS_DITHER | D3DPRASTERCAPS_ZTEST | D3DPRASTERCAPS_FOGVERTEX | D3DPRASTERCAPS_FOGTABLE | D3DPRASTERCAPS_MIPMAPLODBIAS |
                    D3DPRASTERCAPS_SCISSORTEST | D3DPRASTERCAPS_ANISOTROPY;
    c->ZCmpCaps = c->AlphaCmpCaps = 0xFF;
    c->SrcBlendCaps = c->DestBlendCaps = 0x3FFF;
    c->ShadeCaps = D3DPSHADECAPS_COLORGOURAUDRGB | D3DPSHADECAPS_SPECULARGOURAUDRGB | D3DPSHADECAPS_ALPHAGOURAUDBLEND | D3DPSHADECAPS_FOGGOURAUD;
    c->TextureCaps = D3DPTEXTURECAPS_PERSPECTIVE | D3DPTEXTURECAPS_ALPHA | D3DPTEXTURECAPS_VOLUMEMAP | D3DPTEXTURECAPS_MIPMAP | D3DPTEXTURECAPS_MIPVOLUMEMAP |
                     D3DPTEXTURECAPS_CUBEMAP | D3DPTEXTURECAPS_MIPCUBEMAP | D3DPTEXTURECAPS_PROJECTED;
    c->TextureFilterCaps = c->VolumeTextureFilterCaps = c->CubeTextureFilterCaps = 0x07030700;
    c->TextureAddressCaps = c->VolumeTextureAddressCaps = 0x3F;
    c->LineCaps = D3DLINECAPS_TEXTURE | D3DLINECAPS_ZTEST | D3DLINECAPS_BLEND | D3DLINECAPS_ALPHACMP | D3DLINECAPS_FOG;
    c->MaxTextureWidth = c->MaxTextureHeight = 16384;
    c->MaxVolumeExtent = 8192;
    c->MaxTextureRepeat = 8192;
    c->MaxTextureAspectRatio = 16384;
    c->MaxAnisotropy = 16;
    c->MaxVertexW = 1e10f;
    c->StencilCaps = 0xFF;
    c->FVFCaps = 8;
    c->TextureOpCaps = 0x03FFFFFF;
    c->MaxTextureBlendStages = 8;
    c->MaxSimultaneousTextures = 8;
    c->VertexProcessingCaps = 0x7B;
    c->MaxActiveLights = 8;
    c->MaxUserClipPlanes = 6;
    c->MaxVertexBlendMatrices = 4;
    c->MaxVertexBlendMatrixIndex = 0;
    c->MaxPointSize = 256;
    c->MaxPrimitiveCount = 0x00555555;
    c->MaxVertexIndex = 0x00FFFFFF;
    c->MaxStreams = 16;
    c->MaxStreamStride = 508;
    c->VertexShaderVersion = D3DVS_VERSION(3, 0);
    c->MaxVertexShaderConst = 256;
    c->PixelShaderVersion = D3DPS_VERSION(3, 0);
    c->PixelShader1xMaxValue = 65504;
    c->DevCaps2 = D3DDEVCAPS2_STREAMOFFSET | D3DDEVCAPS2_CAN_STRETCHRECT_FROM_TEXTURES;
    c->NumSimultaneousRTs = 4;
    c->StretchRectFilterCaps = 0x03000300;
    c->VS20Caps.Caps = 1;
    c->VS20Caps.DynamicFlowControlDepth = 24;
    c->VS20Caps.NumTemps = 32;
    c->VS20Caps.StaticFlowControlDepth = 4;
    c->PS20Caps.Caps = 0x1F;
    c->PS20Caps.DynamicFlowControlDepth = 24;
    c->PS20Caps.NumTemps = 32;
    c->PS20Caps.StaticFlowControlDepth = 4;
    c->PS20Caps.NumInstructionSlots = 512;
    c->DeclTypes = 0x3FF;
    c->MaxVShaderInstructionsExecuted = 0xFFFFFFFF;
    c->MaxPShaderInstructionsExecuted = 0xFFFFFFFF;
    c->MaxVertexShader30InstructionSlots = 32768;
    c->MaxPixelShader30InstructionSlots = 32768;
}

HRESULT Direct3D::GetAdapterIdentifier(UINT, DWORD, D3DADAPTER_IDENTIFIER9 *out) {
    memset(out, 0, sizeof(*out));
    strcpy(out->Driver, "webgpu");
    strcpy(out->Description, "WebGPU D3D9 subset");
    return D3D_OK;
}

HRESULT Direct3D::EnumAdapterModes(UINT, D3DFORMAT format, UINT, D3DDISPLAYMODE *out) {
    *out = {1920, 1080, 60, format};
    return D3D_OK;
}

HRESULT Direct3D::GetAdapterDisplayMode(UINT, D3DDISPLAYMODE *out) {
    *out = {1920, 1080, 60, D3DFMT_X8R8G8B8};
    return D3D_OK;
}

HRESULT Direct3D::GetDeviceCaps(UINT, D3DDEVTYPE, D3DCAPS9 *out) {
    fillCaps(out);
    return D3D_OK;
}

HRESULT Direct3D::CreateDevice(UINT, D3DDEVTYPE, HWND, DWORD, D3DPRESENT_PARAMETERS *pp, IDirect3DDevice9 **out) {
    *out = new Device(this, *pp, backend);
    return D3D_OK;
}

static void defaultState(DeviceState &s) {
    s = DeviceState{};
    DWORD one = 0x3F800000, sixtyFour = 0x42800000;
    s.rs[D3DRS_ZENABLE] = D3DZB_TRUE;
    s.rs[D3DRS_FILLMODE] = D3DFILL_SOLID;
    s.rs[D3DRS_SHADEMODE] = D3DSHADE_GOURAUD;
    s.rs[D3DRS_ZWRITEENABLE] = TRUE;
    s.rs[D3DRS_LASTPIXEL] = TRUE;
    s.rs[D3DRS_SRCBLEND] = D3DBLEND_ONE;
    s.rs[D3DRS_DESTBLEND] = D3DBLEND_ZERO;
    s.rs[D3DRS_CULLMODE] = D3DCULL_CCW;
    s.rs[D3DRS_ZFUNC] = D3DCMP_LESSEQUAL;
    s.rs[D3DRS_ALPHAFUNC] = D3DCMP_ALWAYS;
    s.rs[D3DRS_FOGSTART] = 0;
    s.rs[D3DRS_FOGEND] = one;
    s.rs[D3DRS_FOGDENSITY] = one;
    s.rs[D3DRS_STENCILFUNC] = D3DCMP_ALWAYS;
    s.rs[D3DRS_STENCILMASK] = s.rs[D3DRS_STENCILWRITEMASK] = 0xFFFFFFFF;
    s.rs[D3DRS_TEXTUREFACTOR] = 0xFFFFFFFF;
    s.rs[D3DRS_CLIPPING] = TRUE;
    s.rs[D3DRS_LIGHTING] = TRUE;
    s.rs[D3DRS_COLORVERTEX] = TRUE;
    s.rs[D3DRS_LOCALVIEWER] = TRUE;
    s.rs[D3DRS_DIFFUSEMATERIALSOURCE] = D3DMCS_COLOR1;
    s.rs[D3DRS_SPECULARMATERIALSOURCE] = D3DMCS_COLOR2;
    s.rs[D3DRS_POINTSIZE] = one;
    s.rs[D3DRS_POINTSIZE_MIN] = one;
    s.rs[D3DRS_POINTSIZE_MAX] = sixtyFour;
    s.rs[D3DRS_POINTSCALE_A] = one;
    s.rs[D3DRS_MULTISAMPLEANTIALIAS] = TRUE;
    s.rs[D3DRS_MULTISAMPLEMASK] = 0xFFFFFFFF;
    s.rs[D3DRS_COLORWRITEENABLE] = 0xF;
    s.rs[D3DRS_COLORWRITEENABLE1] = s.rs[D3DRS_COLORWRITEENABLE2] = s.rs[D3DRS_COLORWRITEENABLE3] = 0xF;
    s.rs[D3DRS_BLENDOP] = D3DBLENDOP_ADD;
    s.rs[D3DRS_SRCBLENDALPHA] = D3DBLEND_ONE;
    s.rs[D3DRS_DESTBLENDALPHA] = D3DBLEND_ZERO;
    s.rs[D3DRS_BLENDOPALPHA] = D3DBLENDOP_ADD;
    s.rs[D3DRS_BLENDFACTOR] = 0xFFFFFFFF;
    for (int i = 0; i < 8; i++) {
        s.tss[i][D3DTSS_COLOROP] = i ? D3DTOP_DISABLE : D3DTOP_MODULATE;
        s.tss[i][D3DTSS_ALPHAOP] = i ? D3DTOP_DISABLE : D3DTOP_SELECTARG1;
        s.tss[i][D3DTSS_COLORARG1] = s.tss[i][D3DTSS_ALPHAARG1] = D3DTA_TEXTURE;
        s.tss[i][D3DTSS_COLORARG2] = s.tss[i][D3DTSS_ALPHAARG2] = D3DTA_CURRENT;
        s.tss[i][D3DTSS_TEXCOORDINDEX] = i;
        s.tss[i][D3DTSS_COLORARG0] = s.tss[i][D3DTSS_ALPHAARG0] = s.tss[i][D3DTSS_RESULTARG] = D3DTA_CURRENT;
    }
    for (int i = 0; i < 16; i++) {
        s.ss[i][D3DSAMP_ADDRESSU] = s.ss[i][D3DSAMP_ADDRESSV] = s.ss[i][D3DSAMP_ADDRESSW] = D3DTADDRESS_WRAP;
        s.ss[i][D3DSAMP_MAGFILTER] = s.ss[i][D3DSAMP_MINFILTER] = D3DTEXF_POINT;
        s.ss[i][D3DSAMP_MIPFILTER] = D3DTEXF_NONE;
        s.ss[i][D3DSAMP_MAXANISOTROPY] = 1;
    }
    D3DMATRIX identity = {};
    identity._11 = identity._22 = identity._33 = identity._44 = 1;
    for (int t : {int(D3DTS_VIEW), int(D3DTS_PROJECTION), int(D3DTS_WORLD)})
        s.transforms[t] = identity;
}

Device::Device(Direct3D *d3d, const D3DPRESENT_PARAMETERS &pp, Backend *backend) : d3d(d3d), pp(pp), backend(backend) {
    defaultState(state);
    createSwapChain();
}

HRESULT Device::Reset(D3DPRESENT_PARAMETERS *next) {
    Surface *oldColor = backBuffer, *oldDepth = autoDepth;
    pp = *next;
    createSwapChain();
    oldColor->Release();
    oldDepth->Release();
    return D3D_OK;
}

void Device::createSwapChain() {
    D3DSURFACE_DESC desc = {};
    desc.Format = pp.BackBufferFormat;
    desc.Type = D3DRTYPE_SURFACE;
    desc.Usage = D3DUSAGE_RENDERTARGET;
    desc.Pool = D3DPOOL_DEFAULT;
    desc.Width = pp.BackBufferWidth;
    desc.Height = pp.BackBufferHeight;
    backBuffer = new Surface(this, desc, nullptr, 0);
    desc.Format = pp.AutoDepthStencilFormat;
    desc.Usage = D3DUSAGE_DEPTHSTENCIL;
    autoDepth = new Surface(this, desc, nullptr, 0);
    state.rt[0] = backBuffer;
    state.depth = pp.EnableAutoDepthStencil ? autoDepth : nullptr;
    state.viewport = {0, 0, pp.BackBufferWidth, pp.BackBufferHeight, 0, 1};
}

HRESULT Device::GetDirect3D(IDirect3D9 **out) {
    d3d->AddRef();
    *out = d3d;
    return D3D_OK;
}

HRESULT Device::GetDeviceCaps(D3DCAPS9 *out) {
    fillCaps(out);
    return D3D_OK;
}

HRESULT Device::GetDisplayMode(UINT, D3DDISPLAYMODE *out) {
    return d3d->GetAdapterDisplayMode(0, out);
}

HRESULT Device::Present(const RECT *, const RECT *, HWND, const RGNDATA *) {
    d3d9_note("call", "Present");
    backend->present(*this);
    return D3D_OK;
}

HRESULT Device::GetBackBuffer(UINT, UINT, D3DBACKBUFFER_TYPE, IDirect3DSurface9 **out) {
    backBuffer->AddRef();
    *out = backBuffer;
    return D3D_OK;
}

HRESULT Device::CreateTexture(UINT w, UINT h, UINT levels, DWORD usage, D3DFORMAT format, D3DPOOL pool, IDirect3DTexture9 **out, HANDLE *) {
    d3d9_note("texture", "fmt=" + num(format) + " pool=" + num(pool) + " usage=" + num(usage) + " levels=" + num(levels) + " " + num(w) + "x" + num(h));
    *out = new Texture(this, w, h, levels, usage, format, pool);
    return D3D_OK;
}

HRESULT Device::CreateVolumeTexture(UINT w, UINT h, UINT d, UINT levels, DWORD usage, D3DFORMAT format, D3DPOOL pool, IDirect3DVolumeTexture9 **out, HANDLE *) {
    d3d9_note("texture", "volume fmt=" + num(format) + " pool=" + num(pool) + " usage=" + num(usage) + " levels=" + num(levels) + " " + num(w) + "x" + num(h) + "x" + num(d));
    *out = new VolumeTexture(this, w, h, d, levels, usage, format, pool);
    return D3D_OK;
}

HRESULT Device::CreateRenderTarget(UINT w, UINT h, D3DFORMAT format, D3DMULTISAMPLE_TYPE, DWORD, WINBOOL, IDirect3DSurface9 **out, HANDLE *) {
    d3d9_note("texture", "rendertarget fmt=" + num(format));
    D3DSURFACE_DESC desc = {format, D3DRTYPE_SURFACE, D3DUSAGE_RENDERTARGET, D3DPOOL_DEFAULT, D3DMULTISAMPLE_NONE, 0, w, h};
    *out = new Surface(this, desc, nullptr, 0);
    return D3D_OK;
}

HRESULT Device::CreateDepthStencilSurface(UINT w, UINT h, D3DFORMAT format, D3DMULTISAMPLE_TYPE, DWORD, WINBOOL, IDirect3DSurface9 **out, HANDLE *) {
    d3d9_note("texture", "depth fmt=" + num(format) + " " + num(w) + "x" + num(h));
    D3DSURFACE_DESC desc = {format, D3DRTYPE_SURFACE, D3DUSAGE_DEPTHSTENCIL, D3DPOOL_DEFAULT, D3DMULTISAMPLE_NONE, 0, w, h};
    *out = new Surface(this, desc, nullptr, 0);
    return D3D_OK;
}

HRESULT Device::CreateOffscreenPlainSurface(UINT w, UINT h, D3DFORMAT format, D3DPOOL pool, IDirect3DSurface9 **out, HANDLE *) {
    d3d9_note("texture", "offscreen fmt=" + num(format) + " pool=" + num(pool));
    D3DSURFACE_DESC desc = {format, D3DRTYPE_SURFACE, 0, pool, D3DMULTISAMPLE_NONE, 0, w, h};
    *out = new Surface(this, desc, nullptr, 0);
    return D3D_OK;
}

HRESULT Device::StretchRect(IDirect3DSurface9 *src, const RECT *srcRect, IDirect3DSurface9 *dst, const RECT *dstRect, D3DTEXTUREFILTERTYPE filter) {
    auto *s = static_cast<Surface *>(src), *d = static_cast<Surface *>(dst);
    d3d9_note("call", "StretchRect src=" + num(s->desc.Format) + " dst=" + num(d->desc.Format) + " filter=" + num(filter));
    backend->stretch(*this, s, srcRect, d, dstRect, filter);
    return D3D_OK;
}

HRESULT Device::UpdateTexture(IDirect3DBaseTexture9 *src, IDirect3DBaseTexture9 *dst) {
    if (src->GetType() != D3DRTYPE_TEXTURE || dst->GetType() != D3DRTYPE_TEXTURE)
        return D3DERR_INVALIDCALL;
    auto *s = static_cast<Texture *>(src), *d = static_cast<Texture *>(dst);
    d3d9_note("call", "UpdateTexture fmt=" + num(s->format));
    for (size_t i = 0; i < s->levels.size() && i < d->levels.size(); i++) {
        d->levels[i]->bits = s->levels[i]->bits;
        backend->unlocked(*this, d->levels[i], 0);
    }
    return D3D_OK;
}

HRESULT Device::GetRenderTargetData(IDirect3DSurface9 *src, IDirect3DSurface9 *dst) {
    d3d9_note("call", "GetRenderTargetData");
    backend->readback(*this, static_cast<Surface *>(src), static_cast<Surface *>(dst));
    return D3D_OK;
}

HRESULT Device::SetRenderTarget(DWORD index, IDirect3DSurface9 *surface) {
    if (index >= 4)
        return D3DERR_INVALIDCALL;
    auto *s = static_cast<Surface *>(surface);
    d3d9_note("call", "SetRenderTarget" + std::string(index ? " mrt" : "") + (s ? " fmt=" + num(s->desc.Format) : " null"));
    state.rt[index] = s;
    if (index == 0 && s)
        state.viewport = {0, 0, s->desc.Width, s->desc.Height, 0, 1};
    return D3D_OK;
}

HRESULT Device::GetRenderTarget(DWORD index, IDirect3DSurface9 **out) {
    if (index >= 4 || !state.rt[index])
        return D3DERR_NOTFOUND;
    state.rt[index]->AddRef();
    *out = state.rt[index];
    return D3D_OK;
}

HRESULT Device::SetDepthStencilSurface(IDirect3DSurface9 *surface) {
    state.depth = static_cast<Surface *>(surface);
    return D3D_OK;
}

HRESULT Device::GetDepthStencilSurface(IDirect3DSurface9 **out) {
    if (!state.depth) {
        *out = nullptr;
        return D3DERR_NOTFOUND;
    }
    state.depth->AddRef();
    *out = state.depth;
    return D3D_OK;
}

HRESULT Device::BeginScene() {
    d3d9_note("call", "BeginScene");
    return D3D_OK;
}

HRESULT Device::EndScene() {
    return D3D_OK;
}

HRESULT Device::Clear(DWORD count, const D3DRECT *, DWORD flags, D3DCOLOR color, float z, DWORD) {
    d3d9_note("call", "Clear flags=" + num(flags) + (count ? " rects" : ""));
    backend->clear(*this, flags, color, z);
    return D3D_OK;
}

HRESULT Device::SetTransform(D3DTRANSFORMSTATETYPE type, const D3DMATRIX *m) {
    d3d9_note("transform", num(type));
    state.transforms[type] = *m;
    return D3D_OK;
}

HRESULT Device::GetTransform(D3DTRANSFORMSTATETYPE type, D3DMATRIX *m) {
    *m = state.transforms[type];
    return D3D_OK;
}

HRESULT Device::SetViewport(const D3DVIEWPORT9 *v) {
    state.viewport = *v;
    return D3D_OK;
}

HRESULT Device::GetViewport(D3DVIEWPORT9 *v) {
    *v = state.viewport;
    return D3D_OK;
}

HRESULT Device::SetMaterial(const D3DMATERIAL9 *) {
    d3d9_note("call", "SetMaterial");
    return D3D_OK;
}

HRESULT Device::SetRenderState(D3DRENDERSTATETYPE s, DWORD value) {
    if (unsigned(s) >= 256)
        return D3DERR_INVALIDCALL;
    d3d9_note("renderstate", num(s) + "=" + num(value));
    state.rs[s] = value;
    return D3D_OK;
}

HRESULT Device::GetRenderState(D3DRENDERSTATETYPE s, DWORD *value) {
    *value = state.rs[s & 255];
    return D3D_OK;
}

HRESULT Device::GetTexture(DWORD stage, IDirect3DBaseTexture9 **out) {
    *out = state.textures[stage & 15];
    if (*out)
        (*out)->AddRef();
    return D3D_OK;
}

HRESULT Device::SetTexture(DWORD stage, IDirect3DBaseTexture9 *texture) {
    if (stage >= 16)
        return D3DERR_INVALIDCALL;
    state.textures[stage] = texture;
    return D3D_OK;
}

HRESULT Device::GetTextureStageState(DWORD stage, D3DTEXTURESTAGESTATETYPE type, DWORD *value) {
    *value = state.tss[stage & 7][type % 33];
    return D3D_OK;
}

HRESULT Device::SetTextureStageState(DWORD stage, D3DTEXTURESTAGESTATETYPE type, DWORD value) {
    if (stage >= 8 || unsigned(type) >= 33)
        return D3DERR_INVALIDCALL;
    d3d9_note("texturestage", num(stage) + ":" + num(type) + "=" + num(value));
    state.tss[stage][type] = value;
    return D3D_OK;
}

HRESULT Device::GetSamplerState(DWORD sampler, D3DSAMPLERSTATETYPE type, DWORD *value) {
    *value = state.ss[sampler & 15][type % 14];
    return D3D_OK;
}

HRESULT Device::SetSamplerState(DWORD sampler, D3DSAMPLERSTATETYPE type, DWORD value) {
    if (sampler >= 16 || unsigned(type) >= 14)
        return D3DERR_INVALIDCALL;
    d3d9_note("samplerstate", num(sampler) + ":" + num(type) + "=" + num(value));
    state.ss[sampler][type] = value;
    return D3D_OK;
}

void Device::draw(const DrawCall &call) {
    backend->draw(*this, call);
}

HRESULT Device::DrawPrimitive(D3DPRIMITIVETYPE type, UINT, UINT count) {
    d3d9_note("call", "DrawPrimitive(vertex buffer)");
    return D3D_OK;
}

HRESULT Device::DrawPrimitiveUP(D3DPRIMITIVETYPE type, UINT count, const void *data, UINT stride) {
    draw({type, count, d3d9_vertex_count(type, count), data, stride, nullptr, D3DFMT_UNKNOWN, 0});
    return D3D_OK;
}

HRESULT Device::DrawIndexedPrimitiveUP(D3DPRIMITIVETYPE type, UINT minIndex, UINT vertices, UINT count, const void *indices, D3DFORMAT indexFormat,
                                       const void *data, UINT stride) {
    draw({type, count, minIndex + vertices, data, stride, indices, indexFormat, d3d9_vertex_count(type, count)});
    return D3D_OK;
}

HRESULT Device::CreateVertexDeclaration(const D3DVERTEXELEMENT9 *elements, IDirect3DVertexDeclaration9 **out) {
    auto *decl = new VertexDeclaration(this, elements);
    d3d9_note("vertexdecl", decl->key);
    *out = decl;
    return D3D_OK;
}

HRESULT Device::SetVertexDeclaration(IDirect3DVertexDeclaration9 *decl) {
    state.decl = static_cast<VertexDeclaration *>(decl);
    if (decl)
        state.fvf = 0;
    return D3D_OK;
}

HRESULT Device::GetVertexDeclaration(IDirect3DVertexDeclaration9 **out) {
    *out = state.decl;
    if (state.decl)
        state.decl->AddRef();
    return D3D_OK;
}

HRESULT Device::SetFVF(DWORD fvf) {
    state.fvf = fvf;
    state.decl = nullptr;
    return D3D_OK;
}

HRESULT Device::GetFVF(DWORD *fvf) {
    *fvf = state.fvf;
    return D3D_OK;
}

HRESULT Device::CreateVertexShader(const DWORD *code, IDirect3DVertexShader9 **out) {
    auto *s = new VertexShader(this, code);
    backend->shaderCreated(*this, false, s->code, s->hash);
    *out = s;
    return D3D_OK;
}

HRESULT Device::SetVertexShader(IDirect3DVertexShader9 *shader) {
    state.vs = static_cast<VertexShader *>(shader);
    return D3D_OK;
}

HRESULT Device::GetVertexShader(IDirect3DVertexShader9 **out) {
    *out = state.vs;
    if (state.vs)
        state.vs->AddRef();
    return D3D_OK;
}

HRESULT Device::SetVertexShaderConstantF(UINT start, const float *data, UINT count) {
    if (start + count > 256)
        return D3DERR_INVALIDCALL;
    d3d9_note("constants", "vsF c" + num(start) + " x" + num(count));
    memcpy(state.vsF[start], data, count * 16);
    return D3D_OK;
}

HRESULT Device::SetVertexShaderConstantI(UINT start, const int *, UINT count) {
    d3d9_note("constants", "vsI i" + num(start) + " x" + num(count));
    return D3D_OK;
}

HRESULT Device::SetVertexShaderConstantB(UINT start, const BOOL *, UINT count) {
    d3d9_note("constants", "vsB b" + num(start) + " x" + num(count));
    return D3D_OK;
}

HRESULT Device::CreatePixelShader(const DWORD *code, IDirect3DPixelShader9 **out) {
    auto *s = new PixelShader(this, code);
    backend->shaderCreated(*this, true, s->code, s->hash);
    s->backend = backend->pixelShader(*this, s->code);
    *out = s;
    return D3D_OK;
}

HRESULT Device::SetPixelShader(IDirect3DPixelShader9 *shader) {
    state.ps = static_cast<PixelShader *>(shader);
    return D3D_OK;
}

HRESULT Device::GetPixelShader(IDirect3DPixelShader9 **out) {
    *out = state.ps;
    if (state.ps)
        state.ps->AddRef();
    return D3D_OK;
}

HRESULT Device::SetPixelShaderConstantF(UINT start, const float *data, UINT count) {
    if (start + count > 224)
        return D3DERR_INVALIDCALL;
    memcpy(state.psF[start], data, count * 16);
    return D3D_OK;
}

HRESULT Device::SetPixelShaderConstantI(UINT start, const int *data, UINT count) {
    d3d9_note("constants", "psI i" + num(start) + " x" + num(count));
    if (start + count <= 16)
        memcpy(state.psI[start], data, count * 16);
    return D3D_OK;
}

HRESULT Device::SetPixelShaderConstantB(UINT start, const BOOL *data, UINT count) {
    d3d9_note("constants", "psB b" + num(start) + " x" + num(count));
    if (start + count <= 16)
        memcpy(&state.psB[start], data, count * sizeof(BOOL));
    return D3D_OK;
}

extern "C" IDirect3D9 *WINAPI Direct3DCreate9(UINT) {
    return nullptr;
}
