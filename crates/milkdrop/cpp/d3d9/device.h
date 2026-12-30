#pragma once

#include "com.h"
#include "stubs.h"

#include <cstdint>
#include <map>
#include <string>
#include <vector>

class Device;
class Texture;

UINT d3d9_bytes_per_pixel(D3DFORMAT format);

class Surface : public ComObject<StubIDirect3DSurface9> {
public:
    Surface(Device *device, const D3DSURFACE_DESC &desc, Texture *container, UINT level);
    ~Surface() override;

    HRESULT STDMETHODCALLTYPE GetDevice(IDirect3DDevice9 **out) override;
    D3DRESOURCETYPE STDMETHODCALLTYPE GetType() override { return D3DRTYPE_SURFACE; }
    HRESULT STDMETHODCALLTYPE GetContainer(REFIID, void **out) override;
    HRESULT STDMETHODCALLTYPE GetDesc(D3DSURFACE_DESC *out) override;
    HRESULT STDMETHODCALLTYPE LockRect(D3DLOCKED_RECT *out, const RECT *rect, DWORD flags) override;
    HRESULT STDMETHODCALLTYPE UnlockRect() override;

    Device *device;
    D3DSURFACE_DESC desc;
    Texture *container;
    UINT level;
    UINT pitch;
    std::vector<uint8_t> bits;
    uint32_t id;
    void *backend = nullptr;
};

class Texture : public ComObject<StubIDirect3DTexture9> {
public:
    Texture(Device *device, UINT width, UINT height, UINT levels, DWORD usage, D3DFORMAT format, D3DPOOL pool);
    ~Texture() override;

    HRESULT STDMETHODCALLTYPE GetDevice(IDirect3DDevice9 **out) override;
    D3DRESOURCETYPE STDMETHODCALLTYPE GetType() override { return D3DRTYPE_TEXTURE; }
    DWORD STDMETHODCALLTYPE GetLevelCount() override { return DWORD(levels.size()); }
    HRESULT STDMETHODCALLTYPE GetLevelDesc(UINT level, D3DSURFACE_DESC *out) override;
    HRESULT STDMETHODCALLTYPE GetSurfaceLevel(UINT level, IDirect3DSurface9 **out) override;
    HRESULT STDMETHODCALLTYPE LockRect(UINT level, D3DLOCKED_RECT *out, const RECT *rect, DWORD flags) override;
    HRESULT STDMETHODCALLTYPE UnlockRect(UINT level) override;
    DWORD STDMETHODCALLTYPE SetLOD(DWORD) override { return 0; }
    DWORD STDMETHODCALLTYPE GetLOD() override { return 0; }
    HRESULT STDMETHODCALLTYPE SetAutoGenFilterType(D3DTEXTUREFILTERTYPE) override { return D3D_OK; }
    void STDMETHODCALLTYPE GenerateMipSubLevels() override {}
    DWORD STDMETHODCALLTYPE SetPriority(DWORD) override { return 0; }
    void STDMETHODCALLTYPE PreLoad() override {}

    Device *device;
    std::vector<Surface *> levels;
    DWORD usage;
    D3DFORMAT format;
    D3DPOOL pool;
    uint32_t id;
    void *backend = nullptr;
};

class VolumeTexture : public ComObject<StubIDirect3DVolumeTexture9> {
public:
    VolumeTexture(Device *device, UINT width, UINT height, UINT depth, UINT levels, DWORD usage, D3DFORMAT format, D3DPOOL pool);
    ~VolumeTexture() override;

    HRESULT STDMETHODCALLTYPE GetDevice(IDirect3DDevice9 **out) override;
    D3DRESOURCETYPE STDMETHODCALLTYPE GetType() override { return D3DRTYPE_VOLUMETEXTURE; }
    DWORD STDMETHODCALLTYPE GetLevelCount() override { return 1; }
    HRESULT STDMETHODCALLTYPE GetLevelDesc(UINT level, D3DVOLUME_DESC *out) override;
    HRESULT STDMETHODCALLTYPE LockBox(UINT level, D3DLOCKED_BOX *out, const D3DBOX *box, DWORD flags) override;
    HRESULT STDMETHODCALLTYPE UnlockBox(UINT level) override;
    DWORD STDMETHODCALLTYPE SetPriority(DWORD) override { return 0; }
    void STDMETHODCALLTYPE PreLoad() override {}

    Device *device;
    D3DVOLUME_DESC desc;
    std::vector<uint8_t> bits;
    uint32_t id;
    void *backend = nullptr;
};

class VertexDeclaration : public ComObject<StubIDirect3DVertexDeclaration9> {
public:
    VertexDeclaration(Device *device, const D3DVERTEXELEMENT9 *elements);
    HRESULT STDMETHODCALLTYPE GetDevice(IDirect3DDevice9 **out) override;
    HRESULT STDMETHODCALLTYPE GetDeclaration(D3DVERTEXELEMENT9 *out, UINT *count) override;

    Device *device;
    std::vector<D3DVERTEXELEMENT9> elements;
    std::string key;
};

template <typename Base>
class Shader : public ComObject<Base> {
public:
    Shader(Device *device, const DWORD *code);
    ~Shader() override;
    HRESULT STDMETHODCALLTYPE GetDevice(IDirect3DDevice9 **out) override;
    HRESULT STDMETHODCALLTYPE GetFunction(void *out, UINT *size) override;

    Device *device;
    std::vector<DWORD> code;
    uint64_t hash;
    void *backend = nullptr;
};

using VertexShader = Shader<StubIDirect3DVertexShader9>;
using PixelShader = Shader<StubIDirect3DPixelShader9>;

struct DeviceState {
    DWORD rs[256];
    DWORD tss[8][33];
    DWORD ss[16][14];
    IDirect3DBaseTexture9 *textures[16];
    Surface *rt[4];
    Surface *depth;
    D3DVIEWPORT9 viewport;
    std::map<int, D3DMATRIX> transforms;
    DWORD fvf;
    VertexDeclaration *decl;
    VertexShader *vs;
    PixelShader *ps;
    float vsF[256][4];
    float psF[224][4];
    int psI[16][4];
    BOOL psB[16];
};

struct DrawCall {
    D3DPRIMITIVETYPE type;
    UINT primitives;
    UINT vertexCount;
    const void *vertices;
    UINT stride;
    const void *indices;
    D3DFORMAT indexFormat;
    UINT indexCount;
};

class Backend {
public:
    virtual ~Backend() = default;
    virtual void draw(Device &device, const DrawCall &call) = 0;
    virtual void clear(Device &device, DWORD flags, D3DCOLOR color, float z) = 0;
    virtual void unlocked(Device &device, Surface *surface, DWORD flags) = 0;
    virtual void unlockedVolume(Device &device, VolumeTexture *volume) = 0;
    virtual void stretch(Device &device, Surface *src, const RECT *srcRect, Surface *dst, const RECT *dstRect, D3DTEXTUREFILTERTYPE filter) = 0;
    virtual void readback(Device &device, Surface *src, Surface *dst) = 0;
    virtual void shaderCreated(Device &device, bool pixel, const std::vector<DWORD> &code, uint64_t hash) = 0;
    virtual void *pixelShader(Device &, const std::vector<DWORD> &) { return nullptr; }
    virtual void textureReleased(uint32_t) {}
    virtual void shaderReleased(void *) {}
    virtual void present(Device &device) = 0;
};

class Direct3D : public ComObject<StubIDirect3D9> {
public:
    explicit Direct3D(Backend *backend) : backend(backend) {}

    UINT STDMETHODCALLTYPE GetAdapterCount() override { return 1; }
    HRESULT STDMETHODCALLTYPE GetAdapterIdentifier(UINT, DWORD, D3DADAPTER_IDENTIFIER9 *out) override;
    UINT STDMETHODCALLTYPE GetAdapterModeCount(UINT, D3DFORMAT) override { return 1; }
    HRESULT STDMETHODCALLTYPE EnumAdapterModes(UINT, D3DFORMAT format, UINT, D3DDISPLAYMODE *out) override;
    HRESULT STDMETHODCALLTYPE GetAdapterDisplayMode(UINT, D3DDISPLAYMODE *out) override;
    HRESULT STDMETHODCALLTYPE CheckDeviceType(UINT, D3DDEVTYPE, D3DFORMAT, D3DFORMAT, WINBOOL) override { return D3D_OK; }
    HRESULT STDMETHODCALLTYPE CheckDeviceFormat(UINT, D3DDEVTYPE, D3DFORMAT, DWORD, D3DRESOURCETYPE, D3DFORMAT) override { return D3D_OK; }
    HRESULT STDMETHODCALLTYPE CheckDepthStencilMatch(UINT, D3DDEVTYPE, D3DFORMAT, D3DFORMAT, D3DFORMAT) override { return D3D_OK; }
    HRESULT STDMETHODCALLTYPE GetDeviceCaps(UINT, D3DDEVTYPE, D3DCAPS9 *out) override;
    HMONITOR STDMETHODCALLTYPE GetAdapterMonitor(UINT) override { return reinterpret_cast<HMONITOR>(1); }
    HRESULT STDMETHODCALLTYPE CreateDevice(UINT, D3DDEVTYPE, HWND, DWORD, D3DPRESENT_PARAMETERS *pp, IDirect3DDevice9 **out) override;

    Backend *backend;
};

class Device : public ComObject<StubIDirect3DDevice9> {
public:
    Device(Direct3D *d3d, const D3DPRESENT_PARAMETERS &pp, Backend *backend);

    HRESULT STDMETHODCALLTYPE TestCooperativeLevel() override { return D3D_OK; }
    UINT STDMETHODCALLTYPE GetAvailableTextureMem() override { return 1u << 30; }
    HRESULT STDMETHODCALLTYPE EvictManagedResources() override { return D3D_OK; }
    HRESULT STDMETHODCALLTYPE GetDirect3D(IDirect3D9 **out) override;
    HRESULT STDMETHODCALLTYPE GetDeviceCaps(D3DCAPS9 *out) override;
    HRESULT STDMETHODCALLTYPE GetDisplayMode(UINT, D3DDISPLAYMODE *out) override;
    HRESULT STDMETHODCALLTYPE Reset(D3DPRESENT_PARAMETERS *) override;
    HRESULT STDMETHODCALLTYPE Present(const RECT *, const RECT *, HWND, const RGNDATA *) override;
    HRESULT STDMETHODCALLTYPE GetBackBuffer(UINT, UINT, D3DBACKBUFFER_TYPE, IDirect3DSurface9 **out) override;
    HRESULT STDMETHODCALLTYPE CreateTexture(UINT w, UINT h, UINT levels, DWORD usage, D3DFORMAT format, D3DPOOL pool, IDirect3DTexture9 **out, HANDLE *) override;
    HRESULT STDMETHODCALLTYPE CreateVolumeTexture(UINT w, UINT h, UINT d, UINT levels, DWORD usage, D3DFORMAT format, D3DPOOL pool, IDirect3DVolumeTexture9 **out, HANDLE *) override;
    HRESULT STDMETHODCALLTYPE CreateRenderTarget(UINT w, UINT h, D3DFORMAT format, D3DMULTISAMPLE_TYPE, DWORD, WINBOOL, IDirect3DSurface9 **out, HANDLE *) override;
    HRESULT STDMETHODCALLTYPE CreateDepthStencilSurface(UINT w, UINT h, D3DFORMAT format, D3DMULTISAMPLE_TYPE, DWORD, WINBOOL, IDirect3DSurface9 **out, HANDLE *) override;
    HRESULT STDMETHODCALLTYPE CreateOffscreenPlainSurface(UINT w, UINT h, D3DFORMAT format, D3DPOOL pool, IDirect3DSurface9 **out, HANDLE *) override;
    HRESULT STDMETHODCALLTYPE StretchRect(IDirect3DSurface9 *src, const RECT *srcRect, IDirect3DSurface9 *dst, const RECT *dstRect, D3DTEXTUREFILTERTYPE filter) override;
    HRESULT STDMETHODCALLTYPE UpdateTexture(IDirect3DBaseTexture9 *src, IDirect3DBaseTexture9 *dst) override;
    HRESULT STDMETHODCALLTYPE GetRenderTargetData(IDirect3DSurface9 *src, IDirect3DSurface9 *dst) override;
    HRESULT STDMETHODCALLTYPE SetRenderTarget(DWORD index, IDirect3DSurface9 *surface) override;
    HRESULT STDMETHODCALLTYPE GetRenderTarget(DWORD index, IDirect3DSurface9 **out) override;
    HRESULT STDMETHODCALLTYPE SetDepthStencilSurface(IDirect3DSurface9 *surface) override;
    HRESULT STDMETHODCALLTYPE GetDepthStencilSurface(IDirect3DSurface9 **out) override;
    HRESULT STDMETHODCALLTYPE BeginScene() override;
    HRESULT STDMETHODCALLTYPE EndScene() override;
    HRESULT STDMETHODCALLTYPE Clear(DWORD count, const D3DRECT *rects, DWORD flags, D3DCOLOR color, float z, DWORD stencil) override;
    HRESULT STDMETHODCALLTYPE SetTransform(D3DTRANSFORMSTATETYPE type, const D3DMATRIX *m) override;
    HRESULT STDMETHODCALLTYPE GetTransform(D3DTRANSFORMSTATETYPE type, D3DMATRIX *m) override;
    HRESULT STDMETHODCALLTYPE SetViewport(const D3DVIEWPORT9 *v) override;
    HRESULT STDMETHODCALLTYPE GetViewport(D3DVIEWPORT9 *v) override;
    HRESULT STDMETHODCALLTYPE SetMaterial(const D3DMATERIAL9 *) override;
    HRESULT STDMETHODCALLTYPE SetRenderState(D3DRENDERSTATETYPE state, DWORD value) override;
    HRESULT STDMETHODCALLTYPE GetRenderState(D3DRENDERSTATETYPE state, DWORD *value) override;
    HRESULT STDMETHODCALLTYPE GetTexture(DWORD stage, IDirect3DBaseTexture9 **out) override;
    HRESULT STDMETHODCALLTYPE SetTexture(DWORD stage, IDirect3DBaseTexture9 *texture) override;
    HRESULT STDMETHODCALLTYPE GetTextureStageState(DWORD stage, D3DTEXTURESTAGESTATETYPE type, DWORD *value) override;
    HRESULT STDMETHODCALLTYPE SetTextureStageState(DWORD stage, D3DTEXTURESTAGESTATETYPE type, DWORD value) override;
    HRESULT STDMETHODCALLTYPE GetSamplerState(DWORD sampler, D3DSAMPLERSTATETYPE type, DWORD *value) override;
    HRESULT STDMETHODCALLTYPE SetSamplerState(DWORD sampler, D3DSAMPLERSTATETYPE type, DWORD value) override;
    HRESULT STDMETHODCALLTYPE DrawPrimitive(D3DPRIMITIVETYPE type, UINT start, UINT count) override;
    HRESULT STDMETHODCALLTYPE DrawPrimitiveUP(D3DPRIMITIVETYPE type, UINT count, const void *data, UINT stride) override;
    HRESULT STDMETHODCALLTYPE DrawIndexedPrimitiveUP(D3DPRIMITIVETYPE type, UINT minIndex, UINT vertices, UINT count, const void *indices, D3DFORMAT indexFormat,
                                                     const void *data, UINT stride) override;
    HRESULT STDMETHODCALLTYPE CreateVertexDeclaration(const D3DVERTEXELEMENT9 *elements, IDirect3DVertexDeclaration9 **out) override;
    HRESULT STDMETHODCALLTYPE SetVertexDeclaration(IDirect3DVertexDeclaration9 *decl) override;
    HRESULT STDMETHODCALLTYPE GetVertexDeclaration(IDirect3DVertexDeclaration9 **out) override;
    HRESULT STDMETHODCALLTYPE SetFVF(DWORD fvf) override;
    HRESULT STDMETHODCALLTYPE GetFVF(DWORD *fvf) override;
    HRESULT STDMETHODCALLTYPE CreateVertexShader(const DWORD *code, IDirect3DVertexShader9 **out) override;
    HRESULT STDMETHODCALLTYPE SetVertexShader(IDirect3DVertexShader9 *shader) override;
    HRESULT STDMETHODCALLTYPE GetVertexShader(IDirect3DVertexShader9 **out) override;
    HRESULT STDMETHODCALLTYPE SetVertexShaderConstantF(UINT start, const float *data, UINT count) override;
    HRESULT STDMETHODCALLTYPE SetVertexShaderConstantI(UINT start, const int *data, UINT count) override;
    HRESULT STDMETHODCALLTYPE SetVertexShaderConstantB(UINT start, const BOOL *data, UINT count) override;
    HRESULT STDMETHODCALLTYPE CreatePixelShader(const DWORD *code, IDirect3DPixelShader9 **out) override;
    HRESULT STDMETHODCALLTYPE SetPixelShader(IDirect3DPixelShader9 *shader) override;
    HRESULT STDMETHODCALLTYPE GetPixelShader(IDirect3DPixelShader9 **out) override;
    HRESULT STDMETHODCALLTYPE SetPixelShaderConstantF(UINT start, const float *data, UINT count) override;
    HRESULT STDMETHODCALLTYPE SetPixelShaderConstantI(UINT start, const int *data, UINT count) override;
    HRESULT STDMETHODCALLTYPE SetPixelShaderConstantB(UINT start, const BOOL *data, UINT count) override;

    uint32_t nextId() { return ++ids; }

    Direct3D *d3d;
    D3DPRESENT_PARAMETERS pp;
    Backend *backend;
    void createSwapChain();
    Surface *backBuffer;
    Surface *autoDepth;
    DeviceState state;

private:
    void draw(const DrawCall &call);
    uint32_t ids = 0;
};

void d3d9_note(const std::string &category, const std::string &key, long count = 1);
const std::map<std::string, std::map<std::string, long>> &d3d9_notes();
UINT d3d9_vertex_size(DWORD fvf);
UINT d3d9_vertex_count(D3DPRIMITIVETYPE type, UINT primitives);
