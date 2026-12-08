#include "com.h"

#include <d3dx9.h>
#include <vkd3d_shader.h>

#include <cstring>
#include <string>
#include <vector>

#undef min
#undef max

static const DWORD ctabTag = 0x42415443;

class Blob : public ComObject<ID3DXBuffer> {
public:
    Blob(const void *data, size_t size) : bytes(static_cast<const unsigned char *>(data), static_cast<const unsigned char *>(data) + size) {}
    void *STDMETHODCALLTYPE GetBufferPointer() override { return bytes.data(); }
    DWORD STDMETHODCALLTYPE GetBufferSize() override { return static_cast<DWORD>(bytes.size()); }

private:
    std::vector<unsigned char> bytes;
};

struct Constant {
    std::string name;
    D3DXCONSTANT_DESC desc;
};

class ConstantTable : public ComObject<ID3DXConstantTable> {
public:
    ConstantTable(const DWORD *code, size_t words) {
        pixelShader = words && (code[0] >> 16) == 0xFFFF;
        for (size_t i = 1; i < words;) {
            DWORD token = code[i];
            if ((token & 0xFFFF) != D3DSIO_COMMENT) {
                i++;
                continue;
            }
            size_t length = (token >> 16) & 0x7FFF;
            if (length >= 1 && i + 1 + length <= words && code[i + 1] == ctabTag) {
                const auto *start = reinterpret_cast<const unsigned char *>(&code[i + 2]);
                blob.assign(start, start + (length - 1) * 4);
                break;
            }
            i += 1 + length;
        }
        parse();
    }

    void *STDMETHODCALLTYPE GetBufferPointer() override { return blob.data(); }
    DWORD STDMETHODCALLTYPE GetBufferSize() override { return static_cast<DWORD>(blob.size()); }

    HRESULT STDMETHODCALLTYPE GetDesc(D3DXCONSTANTTABLE_DESC *out) override {
        *out = desc;
        return D3D_OK;
    }

    HRESULT STDMETHODCALLTYPE GetConstantDesc(D3DXHANDLE handle, D3DXCONSTANT_DESC *out, UINT *count) override {
        const Constant *c = find(handle);
        if (!c)
            return D3DERR_INVALIDCALL;
        if (out)
            *out = c->desc;
        if (count)
            *count = 1;
        return D3D_OK;
    }

    UINT STDMETHODCALLTYPE GetSamplerIndex(D3DXHANDLE handle) override {
        const Constant *c = find(handle);
        return c && c->desc.RegisterSet == D3DXRS_SAMPLER ? c->desc.RegisterIndex : UINT(-1);
    }

    D3DXHANDLE STDMETHODCALLTYPE GetConstant(D3DXHANDLE parent, UINT index) override {
        if (parent || index >= constants.size())
            return nullptr;
        return handleOf(constants[index]);
    }

    D3DXHANDLE STDMETHODCALLTYPE GetConstantByName(D3DXHANDLE parent, const char *name) override {
        if (parent || !name)
            return nullptr;
        for (const Constant &c : constants)
            if (c.name == name)
                return handleOf(c);
        return nullptr;
    }

    D3DXHANDLE STDMETHODCALLTYPE GetConstantElement(D3DXHANDLE handle, UINT index) override {
        const Constant *c = find(handle);
        return c && index == 0 ? handleOf(*c) : nullptr;
    }

    HRESULT STDMETHODCALLTYPE SetDefaults(IDirect3DDevice9 *) override { return D3D_OK; }

    HRESULT STDMETHODCALLTYPE SetValue(IDirect3DDevice9 *device, D3DXHANDLE handle, const void *data, UINT bytes) override {
        return setFloats(device, handle, static_cast<const float *>(data), bytes / sizeof(float));
    }

    HRESULT STDMETHODCALLTYPE SetBool(IDirect3DDevice9 *device, D3DXHANDLE handle, WINBOOL value) override {
        return SetBoolArray(device, handle, &value, 1);
    }

    HRESULT STDMETHODCALLTYPE SetBoolArray(IDirect3DDevice9 *device, D3DXHANDLE handle, const WINBOOL *values, UINT count) override {
        const Constant *c = find(handle);
        if (!c)
            return D3DERR_INVALIDCALL;
        if (c->desc.RegisterSet == D3DXRS_BOOL) {
            std::vector<BOOL> regs(c->desc.RegisterCount, FALSE);
            for (UINT i = 0; i < regs.size() && i < count; i++)
                regs[i] = values[i] ? TRUE : FALSE;
            return pixelShader ? device->SetPixelShaderConstantB(c->desc.RegisterIndex, regs.data(), UINT(regs.size()))
                               : device->SetVertexShaderConstantB(c->desc.RegisterIndex, regs.data(), UINT(regs.size()));
        }
        std::vector<float> floats(count);
        for (UINT i = 0; i < count; i++)
            floats[i] = values[i] ? 1.0f : 0.0f;
        return setFloats(device, handle, floats.data(), count);
    }

    HRESULT STDMETHODCALLTYPE SetInt(IDirect3DDevice9 *device, D3DXHANDLE handle, INT value) override {
        return SetIntArray(device, handle, &value, 1);
    }

    HRESULT STDMETHODCALLTYPE SetIntArray(IDirect3DDevice9 *device, D3DXHANDLE handle, const INT *values, UINT count) override {
        const Constant *c = find(handle);
        if (!c)
            return D3DERR_INVALIDCALL;
        if (c->desc.RegisterSet == D3DXRS_INT4) {
            std::vector<int> regs(c->desc.RegisterCount * 4, 0);
            for (UINT i = 0; i < regs.size() && i < count; i++)
                regs[i] = values[i];
            return pixelShader ? device->SetPixelShaderConstantI(c->desc.RegisterIndex, regs.data(), c->desc.RegisterCount)
                               : device->SetVertexShaderConstantI(c->desc.RegisterIndex, regs.data(), c->desc.RegisterCount);
        }
        std::vector<float> floats(values, values + count);
        return setFloats(device, handle, floats.data(), count);
    }

    HRESULT STDMETHODCALLTYPE SetFloat(IDirect3DDevice9 *device, D3DXHANDLE handle, float value) override {
        return setFloats(device, handle, &value, 1);
    }

    HRESULT STDMETHODCALLTYPE SetFloatArray(IDirect3DDevice9 *device, D3DXHANDLE handle, const float *values, UINT count) override {
        return setFloats(device, handle, values, count);
    }

    HRESULT STDMETHODCALLTYPE SetVector(IDirect3DDevice9 *device, D3DXHANDLE handle, const D3DXVECTOR4 *value) override {
        return SetVectorArray(device, handle, value, 1);
    }

    HRESULT STDMETHODCALLTYPE SetVectorArray(IDirect3DDevice9 *device, D3DXHANDLE handle, const D3DXVECTOR4 *values, UINT count) override {
        const Constant *c = find(handle);
        if (!c)
            return D3DERR_INVALIDCALL;
        std::vector<float> regs(c->desc.RegisterCount * 4, 0.0f);
        UINT columns = c->desc.Columns ? c->desc.Columns : 4;
        for (UINT r = 0; r < c->desc.RegisterCount && r < count; r++)
            for (UINT k = 0; k < columns && k < 4; k++)
                regs[r * 4 + k] = (&values[r].x)[k];
        return writeRegisters(device, *c, regs);
    }

    HRESULT STDMETHODCALLTYPE SetMatrix(IDirect3DDevice9 *device, D3DXHANDLE handle, const D3DXMATRIX *value) override {
        return SetMatrixArray(device, handle, value, 1);
    }

    HRESULT STDMETHODCALLTYPE SetMatrixArray(IDirect3DDevice9 *device, D3DXHANDLE handle, const D3DXMATRIX *values, UINT count) override {
        const Constant *c = find(handle);
        if (!c)
            return D3DERR_INVALIDCALL;
        std::vector<float> regs(c->desc.RegisterCount * 4, 0.0f);
        bool columns = c->desc.Class == D3DXPC_MATRIX_COLUMNS;
        UINT perMatrix = columns ? c->desc.Columns : c->desc.Rows;
        UINT lanes = columns ? c->desc.Rows : c->desc.Columns;
        for (UINT m = 0; m < count; m++)
            for (UINT r = 0; r < perMatrix; r++) {
                UINT reg = m * perMatrix + r;
                if (reg >= c->desc.RegisterCount)
                    break;
                for (UINT k = 0; k < lanes && k < 4; k++)
                    regs[reg * 4 + k] = columns ? values[m].m[k][r] : values[m].m[r][k];
            }
        return writeRegisters(device, *c, regs);
    }

    HRESULT STDMETHODCALLTYPE SetMatrixPointerArray(IDirect3DDevice9 *device, D3DXHANDLE handle, const D3DXMATRIX **values, UINT count) override {
        std::vector<D3DXMATRIX> copies;
        for (UINT i = 0; i < count; i++)
            copies.push_back(*values[i]);
        return SetMatrixArray(device, handle, copies.data(), count);
    }

    HRESULT STDMETHODCALLTYPE SetMatrixTranspose(IDirect3DDevice9 *device, D3DXHANDLE handle, const D3DXMATRIX *value) override {
        return SetMatrixTransposeArray(device, handle, value, 1);
    }

    HRESULT STDMETHODCALLTYPE SetMatrixTransposeArray(IDirect3DDevice9 *device, D3DXHANDLE handle, const D3DXMATRIX *values, UINT count) override {
        std::vector<D3DXMATRIX> transposed(count);
        for (UINT i = 0; i < count; i++)
            for (int r = 0; r < 4; r++)
                for (int k = 0; k < 4; k++)
                    transposed[i].m[r][k] = values[i].m[k][r];
        return SetMatrixArray(device, handle, transposed.data(), count);
    }

    HRESULT STDMETHODCALLTYPE SetMatrixTransposePointerArray(IDirect3DDevice9 *device, D3DXHANDLE handle, const D3DXMATRIX **values, UINT count) override {
        std::vector<D3DXMATRIX> copies;
        for (UINT i = 0; i < count; i++)
            copies.push_back(*values[i]);
        return SetMatrixTransposeArray(device, handle, copies.data(), count);
    }

private:
    template <typename T>
    const T *at(DWORD offset) const {
        return offset + sizeof(T) <= blob.size() ? reinterpret_cast<const T *>(blob.data() + offset) : nullptr;
    }

    const char *string(DWORD offset) const {
        if (offset >= blob.size() || !memchr(blob.data() + offset, 0, blob.size() - offset))
            return "";
        return reinterpret_cast<const char *>(blob.data() + offset);
    }

    void parse() {
        memset(&desc, 0, sizeof(desc));
        const auto *header = at<D3DXSHADER_CONSTANTTABLE>(0);
        if (!header)
            return;
        desc.Creator = string(header->Creator);
        desc.Version = header->Version;
        const auto *infos = at<D3DXSHADER_CONSTANTINFO>(header->ConstantInfo);
        for (DWORD i = 0; infos && i < header->Constants; i++) {
            const auto *info = at<D3DXSHADER_CONSTANTINFO>(header->ConstantInfo + i * sizeof(D3DXSHADER_CONSTANTINFO));
            const auto *type = info ? at<D3DXSHADER_TYPEINFO>(info->TypeInfo) : nullptr;
            if (!type)
                break;
            Constant c;
            c.name = string(info->Name);
            memset(&c.desc, 0, sizeof(c.desc));
            c.desc.RegisterSet = static_cast<D3DXREGISTER_SET>(info->RegisterSet);
            c.desc.RegisterIndex = info->RegisterIndex;
            c.desc.RegisterCount = info->RegisterCount;
            c.desc.Class = static_cast<D3DXPARAMETER_CLASS>(type->Class);
            c.desc.Type = static_cast<D3DXPARAMETER_TYPE>(type->Type);
            c.desc.Rows = type->Rows;
            c.desc.Columns = type->Columns;
            c.desc.Elements = type->Elements;
            c.desc.StructMembers = type->StructMembers;
            c.desc.Bytes = 4 * type->Rows * type->Columns * std::max<UINT>(1, type->Elements);
            c.desc.DefaultValue = info->DefaultValue ? blob.data() + info->DefaultValue : nullptr;
            constants.push_back(c);
        }
        for (Constant &c : constants)
            c.desc.Name = c.name.c_str();
        desc.Constants = static_cast<UINT>(constants.size());
    }

    D3DXHANDLE handleOf(const Constant &c) const {
        return reinterpret_cast<D3DXHANDLE>(&c);
    }

    const Constant *find(D3DXHANDLE handle) const {
        if (!handle || constants.empty())
            return nullptr;
        const auto *c = reinterpret_cast<const Constant *>(handle);
        if (c >= constants.data() && c < constants.data() + constants.size())
            return c;
        for (const Constant &k : constants)
            if (k.name == handle)
                return &k;
        return nullptr;
    }

    HRESULT setFloats(IDirect3DDevice9 *device, D3DXHANDLE handle, const float *values, UINT count) {
        const Constant *c = find(handle);
        if (!c)
            return D3DERR_INVALIDCALL;
        std::vector<float> regs(c->desc.RegisterCount * 4, 0.0f);
        UINT columns = c->desc.Columns ? c->desc.Columns : 4;
        for (UINT i = 0; i < count; i++) {
            UINT reg = i / columns, lane = i % columns;
            if (reg >= c->desc.RegisterCount)
                break;
            regs[reg * 4 + lane] = values[i];
        }
        return writeRegisters(device, *c, regs);
    }

    HRESULT writeRegisters(IDirect3DDevice9 *device, const Constant &c, const std::vector<float> &regs) {
        if (c.desc.RegisterSet != D3DXRS_FLOAT4 || regs.empty())
            return D3D_OK;
        UINT n = static_cast<UINT>(regs.size() / 4);
        return pixelShader ? device->SetPixelShaderConstantF(c.desc.RegisterIndex, regs.data(), n)
                           : device->SetVertexShaderConstantF(c.desc.RegisterIndex, regs.data(), n);
    }

    std::vector<unsigned char> blob;
    std::vector<Constant> constants;
    D3DXCONSTANTTABLE_DESC desc;
    bool pixelShader = false;
};

static std::string targetProfile(const char *profile) {
    return profile && profile[0] == 'v' ? "vs_3_0" : "ps_3_0";
}

HRESULT WINAPI D3DXCompileShader(const char *source, UINT length, const D3DXMACRO *defines, ID3DXInclude *, const char *entry, const char *profile,
                                 DWORD, ID3DXBuffer **shader, ID3DXBuffer **errors, ID3DXConstantTable **table) {
    if (shader)
        *shader = nullptr;
    if (errors)
        *errors = nullptr;
    if (table)
        *table = nullptr;

    std::vector<vkd3d_shader_macro> macros;
    for (const D3DXMACRO *d = defines; d && d->Name; d++)
        macros.push_back({d->Name, d->Definition ? d->Definition : ""});

    std::string target = targetProfile(profile);
    vkd3d_shader_hlsl_source_info hlsl = {};
    hlsl.type = VKD3D_SHADER_STRUCTURE_TYPE_HLSL_SOURCE_INFO;
    hlsl.entry_point = entry;
    hlsl.profile = target.c_str();

    vkd3d_shader_preprocess_info preprocess = {};
    preprocess.type = VKD3D_SHADER_STRUCTURE_TYPE_PREPROCESS_INFO;
    preprocess.next = &hlsl;
    preprocess.macros = macros.data();
    preprocess.macro_count = static_cast<unsigned int>(macros.size());

    vkd3d_shader_compile_option options[] = {
        {VKD3D_SHADER_COMPILE_OPTION_BACKWARD_COMPATIBILITY,
         VKD3D_SHADER_COMPILE_OPTION_DOUBLE_AS_FLOAT_ALIAS | VKD3D_SHADER_COMPILE_OPTION_BACKCOMPAT_ALLOW_HALF_GLOBALS},
    };

    vkd3d_shader_compile_info info = {};
    info.type = VKD3D_SHADER_STRUCTURE_TYPE_COMPILE_INFO;
    info.next = &preprocess;
    info.source.code = source;
    info.source.size = length;
    info.source_type = VKD3D_SHADER_SOURCE_HLSL;
    info.target_type = VKD3D_SHADER_TARGET_D3D_BYTECODE;
    info.options = options;
    info.option_count = sizeof(options) / sizeof(options[0]);
    info.log_level = VKD3D_SHADER_LOG_WARNING;

    vkd3d_shader_code out = {};
    char *messages = nullptr;
    int rc = vkd3d_shader_compile(&info, &out, &messages);
    if (errors && messages && *messages)
        *errors = new Blob(messages, strlen(messages) + 1);
    vkd3d_shader_free_messages(messages);
    if (rc < 0) {
        if (errors && !*errors) {
            std::string text = "vkd3d-shader error " + std::to_string(rc);
            *errors = new Blob(text.c_str(), text.size() + 1);
        }
        return E_FAIL;
    }

    if (table)
        *table = new ConstantTable(static_cast<const DWORD *>(out.code), out.size / sizeof(DWORD));
    if (shader)
        *shader = new Blob(out.code, out.size);
    vkd3d_shader_free_shader_code(&out);
    return D3D_OK;
}
