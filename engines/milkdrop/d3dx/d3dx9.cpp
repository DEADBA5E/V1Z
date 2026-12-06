#include "com.h"

#include <d3dx9.h>

#include <cmath>
#include <cstring>
#include <string>
#include <vector>

#undef min
#undef max

#define STB_IMAGE_IMPLEMENTATION
#define STBI_NO_STDIO
#define STBI_ONLY_JPEG
#define STBI_ONLY_PNG
#define STBI_ONLY_BMP
#define STBI_ONLY_TGA
#include "stb_image.h"

class Buffer : public ComObject<ID3DXBuffer> {
public:
    explicit Buffer(DWORD size) : bytes(size) {}
    void *STDMETHODCALLTYPE GetBufferPointer() override { return bytes.data(); }
    DWORD STDMETHODCALLTYPE GetBufferSize() override { return static_cast<DWORD>(bytes.size()); }

private:
    std::vector<unsigned char> bytes;
};

HRESULT WINAPI D3DXCreateBuffer(DWORD size, ID3DXBuffer **buffer) {
    *buffer = new Buffer(size);
    return D3D_OK;
}

D3DXMATRIX *WINAPI D3DXMatrixMultiply(D3DXMATRIX *out, const D3DXMATRIX *a, const D3DXMATRIX *b) {
    D3DXMATRIX r;
    for (int i = 0; i < 4; i++)
        for (int j = 0; j < 4; j++)
            r.m[i][j] = a->m[i][0] * b->m[0][j] + a->m[i][1] * b->m[1][j] + a->m[i][2] * b->m[2][j] + a->m[i][3] * b->m[3][j];
    *out = r;
    return out;
}

D3DXMATRIX *WINAPI D3DXMatrixRotationX(D3DXMATRIX *out, FLOAT angle) {
    D3DXMatrixIdentity(out);
    out->_22 = out->_33 = cosf(angle);
    out->_23 = sinf(angle);
    out->_32 = -out->_23;
    return out;
}

D3DXMATRIX *WINAPI D3DXMatrixRotationY(D3DXMATRIX *out, FLOAT angle) {
    D3DXMatrixIdentity(out);
    out->_11 = out->_33 = cosf(angle);
    out->_31 = sinf(angle);
    out->_13 = -out->_31;
    return out;
}

D3DXMATRIX *WINAPI D3DXMatrixRotationZ(D3DXMATRIX *out, FLOAT angle) {
    D3DXMatrixIdentity(out);
    out->_11 = out->_22 = cosf(angle);
    out->_12 = sinf(angle);
    out->_21 = -out->_12;
    return out;
}

D3DXMATRIX *WINAPI D3DXMatrixTranslation(D3DXMATRIX *out, FLOAT x, FLOAT y, FLOAT z) {
    D3DXMatrixIdentity(out);
    out->_41 = x;
    out->_42 = y;
    out->_43 = z;
    return out;
}

D3DXMATRIX *WINAPI D3DXMatrixScaling(D3DXMATRIX *out, FLOAT x, FLOAT y, FLOAT z) {
    D3DXMatrixIdentity(out);
    out->_11 = x;
    out->_22 = y;
    out->_33 = z;
    return out;
}

D3DXMATRIX *WINAPI D3DXMatrixOrthoLH(D3DXMATRIX *out, FLOAT w, FLOAT h, FLOAT zn, FLOAT zf) {
    D3DXMatrixIdentity(out);
    out->_11 = 2.0f / w;
    out->_22 = 2.0f / h;
    out->_33 = 1.0f / (zf - zn);
    out->_43 = zn / (zn - zf);
    return out;
}

D3DXVECTOR3 *WINAPI D3DXVec3Normalize(D3DXVECTOR3 *out, const D3DXVECTOR3 *v) {
    FLOAT length = D3DXVec3Length(v);
    if (length == 0.0f)
        *out = D3DXVECTOR3(0, 0, 0);
    else
        *out = *v / length;
    return out;
}

D3DXMATRIX *WINAPI D3DXMatrixLookAtLH(D3DXMATRIX *out, const D3DXVECTOR3 *eye, const D3DXVECTOR3 *at, const D3DXVECTOR3 *up) {
    D3DXVECTOR3 x, y, z = *at - *eye;
    D3DXVec3Normalize(&z, &z);
    D3DXVec3Cross(&x, up, &z);
    D3DXVec3Normalize(&x, &x);
    D3DXVec3Cross(&y, &z, &x);
    D3DXMatrixIdentity(out);
    out->_11 = x.x; out->_21 = x.y; out->_31 = x.z;
    out->_12 = y.x; out->_22 = y.y; out->_32 = y.z;
    out->_13 = z.x; out->_23 = z.y; out->_33 = z.z;
    out->_41 = -D3DXVec3Dot(&x, eye);
    out->_42 = -D3DXVec3Dot(&y, eye);
    out->_43 = -D3DXVec3Dot(&z, eye);
    return out;
}

HRESULT WINAPI D3DXCreateTexture(IDirect3DDevice9 *device, UINT width, UINT height, UINT miplevels, DWORD usage, D3DFORMAT format, D3DPOOL pool, IDirect3DTexture9 **texture) {
    if (width == D3DX_DEFAULT || width == 0)
        width = 256;
    if (height == D3DX_DEFAULT || height == 0)
        height = 256;
    if (miplevels == D3DX_DEFAULT)
        miplevels = 0;
    return device->CreateTexture(width, height, miplevels, usage, format, pool, texture, nullptr);
}

struct Image {
    int width = 0, height = 0;
    std::vector<DWORD> pixels;
};

static bool readFile(const WCHAR *path, std::vector<unsigned char> &out) {
    FILE *f = _wfopen(path, L"rb");
    if (!f)
        return false;
    unsigned char chunk[65536];
    size_t n;
    while ((n = fread(chunk, 1, sizeof(chunk), f)) > 0)
        out.insert(out.end(), chunk, chunk + n);
    fclose(f);
    return true;
}

static bool decode(const std::vector<unsigned char> &file, Image &image, bool &alpha) {
    int channels = 0;
    stbi_uc *rgba = stbi_load_from_memory(file.data(), static_cast<int>(file.size()), &image.width, &image.height, &channels, 4);
    if (!rgba)
        return false;
    alpha = channels == 2 || channels == 4;
    image.pixels.resize(size_t(image.width) * image.height);
    for (size_t i = 0; i < image.pixels.size(); i++) {
        const stbi_uc *p = rgba + i * 4;
        image.pixels[i] = (DWORD(alpha ? p[3] : 255) << 24) | (DWORD(p[0]) << 16) | (DWORD(p[1]) << 8) | p[2];
    }
    stbi_image_free(rgba);
    return true;
}

static D3DXIMAGE_FILEFORMAT fileFormat(const std::vector<unsigned char> &file) {
    if (file.size() >= 4 && file[0] == 0x89 && file[1] == 'P')
        return D3DXIFF_PNG;
    if (file.size() >= 2 && file[0] == 'B' && file[1] == 'M')
        return D3DXIFF_BMP;
    if (file.size() >= 2 && file[0] == 0xFF && file[1] == 0xD8)
        return D3DXIFF_JPG;
    return D3DXIFF_TGA;
}

static DWORD average(DWORD a, DWORD b, DWORD c, DWORD d) {
    DWORD out = 0;
    for (int shift = 0; shift < 32; shift += 8) {
        DWORD sum = ((a >> shift) & 0xff) + ((b >> shift) & 0xff) + ((c >> shift) & 0xff) + ((d >> shift) & 0xff);
        out |= ((sum + 2) / 4) << shift;
    }
    return out;
}

static Image downsample(const Image &src) {
    Image dst;
    dst.width = std::max(1, src.width / 2);
    dst.height = std::max(1, src.height / 2);
    dst.pixels.resize(size_t(dst.width) * dst.height);
    for (int y = 0; y < dst.height; y++) {
        int y0 = std::min(y * 2, src.height - 1), y1 = std::min(y * 2 + 1, src.height - 1);
        for (int x = 0; x < dst.width; x++) {
            int x0 = std::min(x * 2, src.width - 1), x1 = std::min(x * 2 + 1, src.width - 1);
            dst.pixels[size_t(y) * dst.width + x] = average(src.pixels[size_t(y0) * src.width + x0], src.pixels[size_t(y0) * src.width + x1],
                                                            src.pixels[size_t(y1) * src.width + x0], src.pixels[size_t(y1) * src.width + x1]);
        }
    }
    return dst;
}

static Image resample(const Image &src, int width, int height) {
    Image dst;
    dst.width = width;
    dst.height = height;
    dst.pixels.resize(size_t(width) * height);
    for (int y = 0; y < height; y++)
        for (int x = 0; x < width; x++)
            dst.pixels[size_t(y) * width + x] = src.pixels[size_t(y * src.height / height) * src.width + x * src.width / width];
    return dst;
}

static UINT nextPow2(UINT n) {
    UINT p = 1;
    while (p < n)
        p <<= 1;
    return p;
}

static HRESULT upload(IDirect3DTexture9 *texture, const std::vector<Image> &levels) {
    for (UINT level = 0; level < levels.size(); level++) {
        D3DLOCKED_RECT locked;
        HRESULT hr = texture->LockRect(level, &locked, nullptr, 0);
        if (FAILED(hr))
            return hr;
        const Image &image = levels[level];
        for (int y = 0; y < image.height; y++)
            memcpy(static_cast<BYTE *>(locked.pBits) + size_t(y) * locked.Pitch, &image.pixels[size_t(y) * image.width], size_t(image.width) * 4);
        texture->UnlockRect(level);
    }
    return D3D_OK;
}

HRESULT WINAPI D3DXCreateTextureFromFileExW(IDirect3DDevice9 *device, const WCHAR *path, UINT width, UINT height, UINT miplevels, DWORD usage,
                                            D3DFORMAT format, D3DPOOL pool, DWORD, DWORD, D3DCOLOR colorkey, D3DXIMAGE_INFO *info,
                                            PALETTEENTRY *, IDirect3DTexture9 **texture) {
    *texture = nullptr;
    std::vector<unsigned char> file;
    if (!readFile(path, file))
        return D3DXERR_INVALIDDATA;
    Image image;
    bool alpha = false;
    if (!decode(file, image, alpha))
        return D3DXERR_INVALIDDATA;

    if (info) {
        info->Width = image.width;
        info->Height = image.height;
        info->Depth = 1;
        info->MipLevels = 1;
        info->Format = alpha ? D3DFMT_A8R8G8B8 : D3DFMT_X8R8G8B8;
        info->ResourceType = D3DRTYPE_TEXTURE;
        info->ImageFileFormat = fileFormat(file);
    }

    if (colorkey) {
        alpha = true;
        for (DWORD &p : image.pixels)
            if ((p | 0xff000000) == (colorkey | 0xff000000))
                p = 0;
    }

    UINT w = width == D3DX_DEFAULT_NONPOW2 || width == 0 || width == D3DX_FROM_FILE ? image.width : width == D3DX_DEFAULT ? nextPow2(image.width) : width;
    UINT h = height == D3DX_DEFAULT_NONPOW2 || height == 0 || height == D3DX_FROM_FILE ? image.height : height == D3DX_DEFAULT ? nextPow2(image.height) : height;
    if (w != UINT(image.width) || h != UINT(image.height))
        image = resample(image, w, h);

    std::vector<Image> levels{image};
    UINT wanted = miplevels == D3DX_DEFAULT || miplevels == 0 ? 0 : miplevels;
    while ((!wanted || levels.size() < wanted) && (levels.back().width > 1 || levels.back().height > 1))
        levels.push_back(downsample(levels.back()));

    if (format == D3DFMT_UNKNOWN || format == D3DFMT_FROM_FILE)
        format = alpha ? D3DFMT_A8R8G8B8 : D3DFMT_X8R8G8B8;
    if (format != D3DFMT_A8R8G8B8 && format != D3DFMT_X8R8G8B8)
        format = D3DFMT_A8R8G8B8;

    UINT count = static_cast<UINT>(levels.size());
    if (pool != D3DPOOL_DEFAULT) {
        HRESULT hr = device->CreateTexture(w, h, count, usage, format, pool, texture, nullptr);
        if (FAILED(hr))
            return hr;
        return upload(*texture, levels);
    }

    IDirect3DTexture9 *staging = nullptr;
    HRESULT hr = device->CreateTexture(w, h, count, 0, format, D3DPOOL_SYSTEMMEM, &staging, nullptr);
    if (FAILED(hr))
        return hr;
    if (SUCCEEDED(hr = upload(staging, levels)) && SUCCEEDED(hr = device->CreateTexture(w, h, count, usage, format, pool, texture, nullptr)))
        hr = device->UpdateTexture(staging, *texture);
    staging->Release();
    if (FAILED(hr) && *texture) {
        (*texture)->Release();
        *texture = nullptr;
    }
    return hr;
}

HRESULT WINAPI D3DXCreateTextureFromFileW(IDirect3DDevice9 *device, const WCHAR *path, IDirect3DTexture9 **texture) {
    return D3DXCreateTextureFromFileExW(device, path, D3DX_DEFAULT, D3DX_DEFAULT, D3DX_DEFAULT, 0, D3DFMT_UNKNOWN, D3DPOOL_MANAGED,
                                        D3DX_DEFAULT, D3DX_DEFAULT, 0, nullptr, nullptr, texture);
}

HRESULT WINAPI D3DXCreateTextureFromFileA(IDirect3DDevice9 *device, const char *path, IDirect3DTexture9 **texture) {
    std::wstring wide;
    for (const char *p = path; *p; p++)
        wide += static_cast<unsigned char>(*p);
    return D3DXCreateTextureFromFileW(device, wide.c_str(), texture);
}

class Font : public ComObject<ID3DXFont> {
public:
    Font(IDirect3DDevice9 *device, INT height) : device(device), height(height) {}

    HRESULT STDMETHODCALLTYPE GetDevice(IDirect3DDevice9 **out) override {
        device->AddRef();
        *out = device;
        return D3D_OK;
    }
    HRESULT STDMETHODCALLTYPE GetDescA(D3DXFONT_DESCA *desc) override {
        memset(desc, 0, sizeof(*desc));
        desc->Height = height;
        return D3D_OK;
    }
    HRESULT STDMETHODCALLTYPE GetDescW(D3DXFONT_DESCW *desc) override {
        memset(desc, 0, sizeof(*desc));
        desc->Height = height;
        return D3D_OK;
    }
    WINBOOL STDMETHODCALLTYPE GetTextMetricsA(TEXTMETRICA *metrics) override {
        memset(metrics, 0, sizeof(*metrics));
        metrics->tmHeight = height;
        return TRUE;
    }
    WINBOOL STDMETHODCALLTYPE GetTextMetricsW(TEXTMETRICW *metrics) override {
        memset(metrics, 0, sizeof(*metrics));
        metrics->tmHeight = height;
        return TRUE;
    }
    HDC STDMETHODCALLTYPE GetDC() override { return nullptr; }
    HRESULT STDMETHODCALLTYPE GetGlyphData(UINT, IDirect3DTexture9 **, RECT *, POINT *) override { return E_NOTIMPL; }
    HRESULT STDMETHODCALLTYPE PreloadCharacters(UINT, UINT) override { return D3D_OK; }
    HRESULT STDMETHODCALLTYPE PreloadGlyphs(UINT, UINT) override { return D3D_OK; }
    HRESULT STDMETHODCALLTYPE PreloadTextA(const char *, INT) override { return D3D_OK; }
    HRESULT STDMETHODCALLTYPE PreloadTextW(const WCHAR *, INT) override { return D3D_OK; }
    INT STDMETHODCALLTYPE DrawTextA(ID3DXSprite *, const char *, INT, RECT *, DWORD, D3DCOLOR) override { return 0; }
    INT STDMETHODCALLTYPE DrawTextW(ID3DXSprite *, const WCHAR *, INT, RECT *, DWORD, D3DCOLOR) override { return 0; }
    HRESULT STDMETHODCALLTYPE OnLostDevice() override { return D3D_OK; }
    HRESULT STDMETHODCALLTYPE OnResetDevice() override { return D3D_OK; }

private:
    IDirect3DDevice9 *device;
    INT height;
};

HRESULT WINAPI D3DXCreateFontW(IDirect3DDevice9 *device, INT height, UINT, UINT, UINT, WINBOOL, DWORD, DWORD, DWORD, DWORD, const WCHAR *, ID3DXFont **font) {
    *font = new Font(device, height);
    return D3D_OK;
}

HRESULT WINAPI D3DXCreateFontA(IDirect3DDevice9 *device, INT height, UINT, UINT, UINT, WINBOOL, DWORD, DWORD, DWORD, DWORD, const char *, ID3DXFont **font) {
    *font = new Font(device, height);
    return D3D_OK;
}
